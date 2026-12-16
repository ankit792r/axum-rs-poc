//! Errors that any cache backend can return.
//!
//! # Why one error type for every backend?
//!
//! Code that *uses* the cache (handlers, services) should not care whether it
//! is talking to Redis or to an in-memory map. If `RedisCache` returned
//! `redis::RedisError` and `MemoryCache` returned something else, the trait
//! could not have a single signature. So every backend converts its own
//! failures into this one enum.
//!
//! # Why is there no `NotFound` variant?
//!
//! A missing key is not an *error* for a cache, it is a normal outcome (a
//! "cache miss"). That is modelled with `Option`: `get` returns
//! `Ok(None)` on a miss. Errors are reserved for "something went wrong".
//!
//! # `Display` + `std::error::Error`
//!
//! Implementing these two traits makes `CacheError` a "proper" Rust error:
//! it can be printed with `{}`, logged with `tracing`, and converted into
//! `anyhow::Error` with `?`. The crate `thiserror` can generate this
//! boilerplate for you with `#[derive(thiserror::Error)]`; it is written by
//! hand here so you can see what such a derive actually produces.

use std::fmt;

/// Everything that can go wrong while talking to a cache.
#[derive(Debug)]
pub enum CacheError {
    /// The value could not be turned into JSON (on `set`) or the stored JSON
    /// could not be turned back into the requested type (on `get`).
    ///
    /// The second case usually means the shape of a struct changed while old
    /// entries were still cached.
    Serialization(serde_json::Error),

    /// The backend itself failed: Redis is down, the connection dropped, a
    /// command was rejected, and so on.
    ///
    /// It holds a `String` and not `redis::RedisError` so that this enum
    /// does not depend on any one backend.
    Backend(String),
}

/// `Display` is the human-readable message, used by `{}` and by `to_string()`.
impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Serialization(e) => write!(f, "cache serialization error: {e}"),
            Self::Backend(msg) => write!(f, "cache backend error: {msg}"),
        }
    }
}

/// Marks `CacheError` as an error type.
///
/// `source()` returns the underlying error, if there is one, so that tools such
/// as `anyhow` can print the whole chain ("cache serialization error ... caused
/// by: expected value at line 1 column 1").
impl std::error::Error for CacheError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Serialization(e) => Some(e),
            Self::Backend(_) => None,
        }
    }
}

/// `From` impls are what make the `?` operator work.
///
/// When a function returns `Result<_, CacheError>` and you write
/// `serde_json::to_string(&v)?`, the compiler calls
/// `CacheError::from(serde_json_error)` for you.
impl From<serde_json::Error> for CacheError {
    fn from(e: serde_json::Error) -> Self {
        Self::Serialization(e)
    }
}

impl From<redis::RedisError> for CacheError {
    fn from(e: redis::RedisError) -> Self {
        Self::Backend(e.to_string())
    }
}
