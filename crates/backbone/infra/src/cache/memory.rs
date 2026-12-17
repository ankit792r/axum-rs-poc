//! An in-process cache backed by a `HashMap`.
//!
//! Good for tests and local development: nothing else needs to be running.
//! Not good for production with more than one server, because each process
//! has its own map and they do not see each other's entries.
//!
//! # How expiry works
//!
//! Each entry remembers the [`Instant`] at which it expires. Expired entries
//! are removed in two ways:
//!
//! * **Lazily**: `get_raw` and `exists` check the expiry time and treat an
//!   expired entry as missing (and remove it).
//! * **Periodically**: an entry that is never read again would stay in memory
//!   forever. Call [`MemoryCache::spawn_janitor`] once at startup to remove
//!   them in the background, or call [`MemoryCache::purge_expired`] yourself.
//!
//! Redis does the same thing internally: lazy checks on access plus a
//! background sweep.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    time::{Duration, Instant},
};

use async_trait::async_trait;

use super::{Cache, CacheError};

/// One stored value.
///
/// A small named struct reads better than the tuple `(String, Option<Instant>)`:
/// `entry.expires_at` says what it is, `entry.1` does not.
#[derive(Debug, Clone)]
struct Entry {
    value: String,
    /// `None` means the entry never expires.
    expires_at: Option<Instant>,
}

impl Entry {
    fn is_expired(&self, now: Instant) -> bool {
        // `is_some_and` is `Some(x) if f(x)`, else `false`.
        self.expires_at.is_some_and(|at| now >= at)
    }
}

/// In-memory implementation of [`Cache`].
///
/// # `Arc<Mutex<HashMap<..>>>`, layer by layer
///
/// * `HashMap<String, Entry>`: the data.
/// * `Mutex<...>`: methods only get `&self` (a shared reference), yet `set`
///   has to change the map. A `Mutex` gives *interior mutability*: through
///   `&Mutex<T>` you can `lock()` it and get a guard that acts like `&mut T`,
///   with only one guard alive at a time. This also makes it safe to use from
///   many threads (`Sync`).
/// * `Arc<...>`: a reference-counted pointer that is safe to share between
///   threads. Cloning a `MemoryCache` clones the `Arc`, so **all clones share
///   the same map**. Without it, each clone would get its own empty copy.
///
/// # `std::sync::Mutex` or `tokio::sync::Mutex`?
///
/// The standard library mutex is the right choice here, even in async code,
/// because the lock is never held across an `.await`. Every method takes the
/// lock, does a quick map operation, and releases it. Tokio's own docs
/// recommend this. `tokio::sync::Mutex` is only needed when you must keep the
/// lock while awaiting something, and it is slower.
#[derive(Debug, Clone, Default)]
pub struct MemoryCache {
    entries: Arc<Mutex<HashMap<String, Entry>>>,
}

impl MemoryCache {
    /// Creates an empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Locks the map.
    ///
    /// `Mutex::lock` returns `Err` if a thread panicked while holding the lock
    /// ("poisoning"). The mutex does this because the panic may have left the
    /// data half-updated. For this map, every change is a single `insert` or
    /// `remove`, which cannot be left half-done, so it is safe to ignore the
    /// poison and take the data back with `PoisonError::into_inner`. That is
    /// better than making every later request panic too.
    ///
    /// The return type `MutexGuard` unlocks the mutex automatically when it is
    /// dropped (at the end of the caller's scope). This is RAII: you cannot
    /// forget to unlock.
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Removes every expired entry and returns how many were removed.
    pub fn purge_expired(&self) -> usize {
        let now = Instant::now();
        let mut map = self.lock();
        let before = map.len();
        // `retain` keeps only the entries for which the closure returns `true`.
        map.retain(|_, entry| !entry.is_expired(now));
        before - map.len()
    }

    /// Number of entries currently stored, including expired ones that have
    /// not been removed yet.
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// `true` if there are no entries at all.
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    /// Starts a background task that calls [`purge_expired`](Self::purge_expired)
    /// every `every`.
    ///
    /// Must be called from inside a Tokio runtime (for example in `main` after
    /// `#[tokio::main]`), since it uses `tokio::spawn`.
    ///
    /// The task stops by itself once every clone of this cache has been
    /// dropped. You can also stop it early with `handle.abort()`.
    ///
    /// # Why a `Weak` pointer?
    ///
    /// If the task held an `Arc` to the map, the map could never be freed: the
    /// task keeps the `Arc` alive, and the task runs as long as the map exists.
    /// A [`Weak`] pointer does not keep the data alive. Each loop the task calls
    /// `upgrade()`, which gives back an `Arc` if the map still exists and
    /// `None` if it has been dropped, at which point the task returns.
    pub fn spawn_janitor(&self, every: Duration) -> tokio::task::JoinHandle<()> {
        let weak: Weak<Mutex<HashMap<String, Entry>>> = Arc::downgrade(&self.entries);

        // `async move` moves `weak` into the future, so the task owns it.
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(every);
            // The first tick of `interval` fires right away; skip it.
            ticker.tick().await;

            loop {
                ticker.tick().await;

                let Some(entries) = weak.upgrade() else {
                    tracing::debug!("memory cache dropped, janitor stopping");
                    return;
                };

                let removed = MemoryCache { entries }.purge_expired();
                if removed > 0 {
                    tracing::debug!(removed, "memory cache janitor purged expired entries");
                }
                // The temporary `MemoryCache` (and its `Arc`) is dropped here,
                // so the task does not keep the map alive while it sleeps.
            }
        })
    }
}

#[async_trait]
impl Cache for MemoryCache {
    async fn get_raw(&self, key: &str) -> Result<Option<String>, CacheError> {
        let mut map = self.lock();

        // `get` borrows the map. We must finish with that borrow before we can
        // call `remove` (which needs it mutably), so first copy out what we
        // need: whether it expired, and a clone of the value.
        let found = map
            .get(key)
            .map(|entry| (entry.is_expired(Instant::now()), entry.value.clone()));

        match found {
            Some((false, value)) => Ok(Some(value)),
            Some((true, _)) => {
                map.remove(key);
                Ok(None)
            }
            None => Ok(None),
        }
    }

    async fn set_raw(
        &self,
        key: &str,
        value: String,
        ttl: Option<Duration>,
    ) -> Result<(), CacheError> {
        // `Option::map` turns `Some(ttl)` into `Some(now + ttl)` and leaves
        // `None` as `None`.
        //
        // `checked_add` returns `None` if the time would overflow (for a huge
        // TTL such as `Duration::MAX`). Treating that as "never expires" is
        // the sensible meaning, and avoids a panic.
        let expires_at = ttl.and_then(|ttl| Instant::now().checked_add(ttl));

        self.lock()
            .insert(key.to_owned(), Entry { value, expires_at });
        Ok(())
    }

    async fn delete(&self, key: &str) -> Result<bool, CacheError> {
        let removed = self.lock().remove(key);
        // An expired entry is "already gone" as far as callers are concerned,
        // so deleting one reports `false`, the same answer Redis would give.
        Ok(removed.is_some_and(|entry| !entry.is_expired(Instant::now())))
    }

    async fn exists(&self, key: &str) -> Result<bool, CacheError> {
        Ok(self.get_raw(key).await?.is_some())
    }

    fn backend(&self) -> &'static str {
        "memory"
    }
}

// `#[cfg(test)]` means this module is only compiled for `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::{CacheExt, SharedCache};
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct User {
        id: u32,
        name: String,
    }

    #[tokio::test]
    async fn set_then_get_returns_the_value() {
        let cache = MemoryCache::new();
        let user = User {
            id: 1,
            name: "Ankit".into(),
        };

        cache.set("user:1", &user, None).await.unwrap();

        let got: Option<User> = cache.get("user:1").await.unwrap();
        assert_eq!(got, Some(user));
    }

    #[tokio::test]
    async fn missing_key_is_none_not_an_error() {
        let cache = MemoryCache::new();
        let got: Option<User> = cache.get("nope").await.unwrap();
        assert_eq!(got, None);
    }

    #[tokio::test]
    async fn entries_expire_after_their_ttl() {
        let cache = MemoryCache::new();
        cache
            .set_raw("k", "v".into(), Some(Duration::from_millis(30)))
            .await
            .unwrap();

        assert!(cache.exists("k").await.unwrap());
        tokio::time::sleep(Duration::from_millis(60)).await;
        assert!(!cache.exists("k").await.unwrap());
    }

    #[tokio::test]
    async fn delete_reports_whether_something_was_removed() {
        let cache = MemoryCache::new();
        cache.set_raw("k", "v".into(), None).await.unwrap();

        assert!(cache.delete("k").await.unwrap());
        assert!(!cache.delete("k").await.unwrap());
    }

    #[tokio::test]
    async fn wrong_type_is_a_serialization_error() {
        let cache = MemoryCache::new();
        cache
            .set_raw("k", "\"not a user\"".into(), None)
            .await
            .unwrap();

        let result = cache.get::<User>("k").await;
        assert!(matches!(result, Err(CacheError::Serialization(_))));
    }

    #[tokio::test]
    async fn clones_share_the_same_data() {
        let a = MemoryCache::new();
        let b = a.clone();

        a.set_raw("k", "v".into(), None).await.unwrap();
        assert_eq!(b.get_raw("k").await.unwrap().as_deref(), Some("v"));
    }

    #[tokio::test]
    async fn purge_removes_only_expired_entries() {
        let cache = MemoryCache::new();
        cache
            .set_raw("short", "v".into(), Some(Duration::from_millis(10)))
            .await
            .unwrap();
        cache.set_raw("forever", "v".into(), None).await.unwrap();

        tokio::time::sleep(Duration::from_millis(30)).await;

        assert_eq!(cache.purge_expired(), 1);
        assert_eq!(cache.len(), 1);
    }

    /// The point of the whole design: typed helpers work through `dyn Cache`.
    #[tokio::test]
    async fn works_through_a_shared_dyn_cache() {
        let cache: SharedCache = Arc::new(MemoryCache::new());
        cache.set("n", &42_u32, None).await.unwrap();

        let n: Option<u32> = cache.get("n").await.unwrap();
        assert_eq!(n, Some(42));
    }
}
