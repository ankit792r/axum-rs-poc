//! A cache backed by a Redis server.
//!
//! Use this in production: every instance of the app talks to the same Redis,
//! so they all see the same entries, and the data survives app restarts.
//!
//! # A note on the name `redis`
//!
//! This file is the module `crate::cache::redis`, and the crate also depends
//! on the external crate called `redis`. Inside *this* file a bare `redis::`
//! already means the external crate (a module is not in scope inside itself),
//! but the leading `::` in `::redis::...` says so explicitly: "start from the
//! list of external crates". It keeps the code readable no matter where it is
//! moved.

use std::time::Duration;

use ::redis::{AsyncTypedCommands, Client, aio::ConnectionManager};
use async_trait::async_trait;

use super::{Cache, CacheError};

/// Redis implementation of [`Cache`].
///
/// # `ConnectionManager`
///
/// The `redis` crate offers several connection types. `ConnectionManager` is
/// the one to use in a server:
///
/// * It is **multiplexed**: one TCP connection carries requests from many
///   tasks at once, so there is no need for a connection pool.
/// * It **reconnects** on its own if the connection drops (e.g. Redis
///   restarts).
/// * It is **cheap to clone**: a clone is just another handle to the same
///   connection. So `RedisCache` can derive `Clone` too.
#[derive(Clone)]
pub struct RedisCache {
    conn: ConnectionManager,
}

impl RedisCache {
    /// Connects to Redis at `url`, for example `redis://127.0.0.1:6379` or
    /// `redis://:password@host:6379/0` (the last number is the database).
    ///
    /// Fails if the URL is malformed or Redis cannot be reached, so a wrong
    /// config is reported at startup rather than on the first request.
    pub async fn connect(url: &str) -> Result<Self, CacheError> {
        // `Client::open` only parses the URL; it does not connect yet.
        // `?` converts `RedisError` into `CacheError` through the
        // `From` impl in `errors.rs`.
        let client: Client = Client::open(url)?;
        let conn = client.get_connection_manager().await?;
        Ok(Self { conn })
    }

    /// Wraps a connection that you have already set up, for example with
    /// custom retry settings from `ConnectionManagerConfig`.
    pub fn from_connection(conn: ConnectionManager) -> Self {
        Self { conn }
    }
}

/// Converts a TTL into whole milliseconds for the Redis `PX` option.
///
/// * Redis rejects an expiry of `0`, so anything under 1 ms is rounded up
///   to 1 ms instead of failing.
/// * `as_millis()` returns a `u128`. `u64::try_from` would fail only for a
///   TTL of more than 500 million years; clamping to `u64::MAX` is fine.
fn ttl_millis(ttl: Duration) -> u64 {
    u64::try_from(ttl.as_millis()).unwrap_or(u64::MAX).max(1)
}

#[async_trait]
impl Cache for RedisCache {
    // Why `self.conn.clone()` in every method?
    //
    // Redis commands need `&mut ConnectionManager`, but trait methods only
    // get `&self`, so we cannot borrow `self.conn` mutably. Cloning gives us
    // our own handle that we *can* mutate. Since a clone shares the same
    // underlying connection, this costs about as much as an `Arc` clone.
    //
    // The methods come from `AsyncTypedCommands`, which has a fixed return
    // type per command (`get` returns `Option<String>`, `del` returns `usize`,
    // and so on). The similar `AsyncCommands` trait lets you pick the return
    // type, which needs more type annotations.

    async fn get_raw(&self, key: &str) -> Result<Option<String>, CacheError> {
        let mut conn = self.conn.clone();
        Ok(conn.get(key).await?)
    }

    async fn set_raw(
        &self,
        key: &str,
        value: String,
        ttl: Option<Duration>,
    ) -> Result<(), CacheError> {
        let mut conn = self.conn.clone();
        match ttl {
            // `SET key value PX <ms>`: store and set the expiry in one atomic
            // command, so the key can never exist without its TTL.
            Some(ttl) => conn.pset_ex(key, value, ttl_millis(ttl)).await?,
            // Plain `SET key value`: no expiry.
            None => conn.set(key, value).await?,
        }
        Ok(())
    }

    async fn delete(&self, key: &str) -> Result<bool, CacheError> {
        let mut conn = self.conn.clone();
        // `DEL` returns how many keys it removed: 0 or 1 for a single key.
        let removed = conn.del(key).await?;
        Ok(removed > 0)
    }

    async fn exists(&self, key: &str) -> Result<bool, CacheError> {
        let mut conn = self.conn.clone();
        Ok(conn.exists(key).await?)
    }

    fn backend(&self) -> &'static str {
        "redis"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::CacheExt;

    #[test]
    fn ttl_is_rounded_up_to_at_least_one_millisecond() {
        assert_eq!(ttl_millis(Duration::ZERO), 1);
        assert_eq!(ttl_millis(Duration::from_micros(10)), 1);
        assert_eq!(ttl_millis(Duration::from_secs(2)), 2000);
        assert_eq!(ttl_millis(Duration::MAX), u64::MAX);
    }

    /// Needs a real Redis, so it is skipped by default. Run it with:
    ///
    /// ```text
    /// docker run --rm -p 6379:6379 redis
    /// cargo test -p infra -- --ignored
    /// ```
    ///
    /// Set `REDIS_URL` to use a different server.
    #[tokio::test]
    #[ignore = "needs a running Redis server"]
    async fn round_trip_against_real_redis() {
        let url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into());
        let cache = RedisCache::connect(&url).await.expect("connect to redis");

        let key = "infra:test:round_trip";
        cache
            .set(key, &vec![1, 2, 3], Some(Duration::from_millis(200)))
            .await
            .unwrap();

        let got: Option<Vec<i32>> = cache.get(key).await.unwrap();
        assert_eq!(got, Some(vec![1, 2, 3]));
        assert!(cache.exists(key).await.unwrap());

        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!cache.exists(key).await.unwrap());
        assert!(!cache.delete(key).await.unwrap());
    }
}
