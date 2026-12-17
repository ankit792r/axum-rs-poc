//! A key/value cache with interchangeable backends.
//!
//! There are two backends:
//!
//! | Backend          | Where data lives        | Shared between servers? | Use it for            |
//! |------------------|-------------------------|-------------------------|-----------------------|
//! | [`MemoryCache`]  | a `HashMap` in this process | no                  | tests, local dev      |
//! | [`RedisCache`]   | a Redis server          | yes                     | production            |
//!
//! Both implement the same trait, [`Cache`], so the rest of the application
//! only ever sees `Arc<dyn Cache>` (aliased as [`SharedCache`]) and never knows
//! which one it got.
//!
//! # Quick start
//!
//! ```no_run
//! use std::time::Duration;
//! use infra::cache::{self, CacheConfig, CacheExt};
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Serialize, Deserialize)]
//! struct User { id: String, name: String }
//!
//! # async fn demo() -> Result<(), infra::cache::CacheError> {
//! // Pick the backend at runtime, from config.
//! let cache = cache::build(&CacheConfig::Memory).await?;
//!
//! let user = User { id: "1".into(), name: "Ankit".into() };
//! cache.set("user:1", &user, Some(Duration::from_secs(60))).await?;
//!
//! // The type you ask for decides what the JSON is turned back into.
//! let cached: Option<User> = cache.get("user:1").await?;
//! # Ok(()) }
//! ```
//!
//! # Design: why two traits?
//!
//! The obvious trait is the one with generic methods:
//!
//! ```ignore
//! trait Cache {
//!     async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, CacheError>;
//! }
//! ```
//!
//! It compiles, but you can **not** write `Arc<dyn Cache>` with it. Here is why.
//!
//! * `dyn Cache` means "some type that implements `Cache`, decided at
//!   runtime". The compiler calls its methods through a *vtable*: a table of
//!   function pointers, one per method.
//! * A generic method like `get<T>` is not one function. The compiler creates
//!   a separate copy for every `T` it is used with (`get::<User>`,
//!   `get::<Session>`, ...). This is called *monomorphization*.
//! * The vtable is built before anyone knows which `T`s will be used, so there
//!   is no way to put "every possible `get::<T>`" into it.
//!
//! Traits that can be used as `dyn Trait` are called *dyn compatible* (older
//! docs say *object safe*). Generic methods break that.
//!
//! The fix used here is a common Rust pattern:
//!
//! 1. [`Cache`]: the **core** trait. It is dyn compatible because it only deals
//!    in plain `String`s. Each backend implements just this.
//! 2. [`CacheExt`]: the **extension** trait. It has the nice generic
//!    `get<T>` / `set<T>` methods, which turn values into JSON and back and then
//!    call the core trait. It is implemented *once*, for every `Cache`,
//!    including `dyn Cache`, by a "blanket impl". Backends never touch it.
//!
//! The same idea shows up in the standard library and popular crates, for
//! example `futures::Stream` + `futures::StreamExt`.
//!
//! # Why `#[async_trait]`?
//!
//! Since Rust 1.75 you can write `async fn` in a trait without any macro. But
//! such a trait is **not** dyn compatible either: every implementation returns
//! a different, unnamed `Future` type, so it cannot go in a vtable.
//!
//! `#[async_trait]` rewrites
//!
//! ```ignore
//! async fn get_raw(&self, key: &str) -> Result<Option<String>, CacheError>;
//! ```
//!
//! into
//!
//! ```ignore
//! fn get_raw<'a>(&'a self, key: &'a str)
//!     -> Pin<Box<dyn Future<Output = Result<Option<String>, CacheError>> + Send + 'a>>;
//! ```
//!
//! Every implementation now returns the *same* type (a boxed future), so the
//! trait works with `dyn`. The cost is one heap allocation per call, which is
//! nothing next to a network round trip to Redis.

pub mod errors;
pub mod memory;
pub mod redis;

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub use self::errors::CacheError;
pub use self::memory::MemoryCache;
// `self::` is required here, not just style: this crate also depends on the
// external `redis` crate, so a bare `redis::` would be ambiguous between that
// crate and our own `cache::redis` module, and the compiler rejects it.
pub use self::redis::RedisCache;

/// The cache handle that the rest of the app should store and pass around.
///
/// * `dyn Cache`: any backend, picked at runtime.
/// * `Arc<...>`: cheap to clone (it only bumps a counter) and safe to share
///   between threads. axum clones your state for every request, so this
///   matters.
pub type SharedCache = Arc<dyn Cache>;

/// The core cache operations that every backend must implement.
///
/// Values are plain strings. To store and load your own types, use the
/// methods from [`CacheExt`], which every `Cache` gets for free.
///
/// # `Send + Sync`
///
/// These are *supertraits*: a type can only implement `Cache` if it is also
/// `Send` (it can be moved to another thread) and `Sync` (it can be used from
/// several threads at once through `&self`). Tokio runs tasks on a thread pool
/// and axum handlers must be `Send`, so a cache that is not thread safe would
/// be useless here. Putting the bounds on the trait means `dyn Cache` is
/// automatically `Send + Sync` as well.
#[async_trait]
pub trait Cache: Send + Sync {
    /// Returns the value stored under `key`, or `None` if there is none or it
    /// has expired.
    async fn get_raw(&self, key: &str) -> Result<Option<String>, CacheError>;

    /// Stores `value` under `key`, replacing anything that was there.
    ///
    /// With `ttl` set to `Some(d)` the entry expires after `d`. With `None` it
    /// is kept until it is deleted.
    async fn set_raw(
        &self,
        key: &str,
        value: String,
        ttl: Option<Duration>,
    ) -> Result<(), CacheError>;

    /// Removes `key`. Returns `true` if something was removed and `false` if
    /// the key was not there.
    async fn delete(&self, key: &str) -> Result<bool, CacheError>;

    /// Returns `true` if `key` holds a value that has not expired.
    async fn exists(&self, key: &str) -> Result<bool, CacheError>;

    fn backend(&self) -> &'static str;
}

/// Typed helpers that store any `serde` type as JSON.
///
/// You never implement this trait yourself: the blanket impl below gives it to
/// every [`Cache`]. You only need to *import* it (`use infra::cache::CacheExt;`)
/// to call its methods, because in Rust a trait's methods are only visible
/// where the trait is in scope.
///
/// # The `?Sized` bound
///
/// By default, every generic type parameter has a hidden `Sized` bound: its
/// size must be known at compile time. `dyn Cache` is *unsized*: it could be a
/// `MemoryCache` or a `RedisCache`, which have different sizes. Writing
/// `?Sized` ("maybe sized") removes that hidden bound so that the blanket impl
/// also covers `dyn Cache`, which is what lets you call `.get::<User>()` on a
/// [`SharedCache`].
#[async_trait]
pub trait CacheExt: Cache {
    /// Loads the JSON stored under `key` and turns it into a `T`.
    ///
    /// Returns `Ok(None)` on a cache miss and [`CacheError::Serialization`]
    /// if the stored JSON does not match `T`.
    ///
    /// `T: DeserializeOwned` means "`T` can be built from JSON without
    /// borrowing from the JSON text", which is needed because the text is a
    /// local `String` that is dropped at the end of this function.
    async fn get<T>(&self, key: &str) -> Result<Option<T>, CacheError>
    where
        T: DeserializeOwned,
    {
        // `?` returns early on error. On success we have an `Option<String>`.
        match self.get_raw(key).await? {
            Some(json) => Ok(Some(serde_json::from_str(&json)?)),
            None => Ok(None),
        }
    }

    /// Turns `value` into JSON and stores it under `key`.
    ///
    /// The value is taken by reference (`&T`): the cache only needs to read it
    /// to make the JSON, so the caller keeps ownership.
    ///
    /// `T: Sync` is needed because `&T` is held across `.await`, so it must
    /// be safe to share with whatever thread resumes the future.
    async fn set<T>(&self, key: &str, value: &T, ttl: Option<Duration>) -> Result<(), CacheError>
    where
        T: Serialize + Sync + ?Sized,
    {
        let json = serde_json::to_string(value)?;
        self.set_raw(key, json, ttl).await
    }
}

/// The blanket impl: "every type `C` that implements `Cache` also implements
/// `CacheExt`". The body is empty because all methods have default bodies.
impl<C: Cache + ?Sized> CacheExt for C {}

/// Which backend to use. Meant to be read from `config.toml`.
///
/// `#[serde(tag = "backend")]` makes serde pick the variant from a field
/// called `backend`, so the config looks like this:
///
/// ```toml
/// [cache]
/// backend = "memory"
/// ```
///
/// or
///
/// ```toml
/// [cache]
/// backend = "redis"
/// url = "redis://127.0.0.1:6379"
/// ```
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(tag = "backend", rename_all = "lowercase")]
pub enum CacheConfig {
    /// In-process cache. The default, since it needs nothing else running.
    #[default]
    Memory,
    /// Redis at the given URL, e.g. `redis://127.0.0.1:6379`.
    Redis { url: String },
}

/// Builds the backend that `config` asks for.
///
/// This is the **only** place in the code that names a concrete backend.
/// Everything else receives a [`SharedCache`], so switching from memory to
/// Redis is a config change, not a code change.
///
/// `Arc::new(MemoryCache::new())` has type `Arc<MemoryCache>`. Because the
/// function returns `Arc<dyn Cache>`, the compiler converts it for you (an
/// "unsized coercion"). That works because `MemoryCache: Cache`.
pub async fn build(config: &CacheConfig) -> Result<SharedCache, CacheError> {
    let cache: SharedCache = match config {
        CacheConfig::Memory => {
            tracing::info!("cache backend: memory");
            Arc::new(MemoryCache::new())
        }
        CacheConfig::Redis { url } => {
            tracing::info!("cache backend: redis");
            Arc::new(RedisCache::connect(url).await?)
        }
    };
    Ok(cache)
}
