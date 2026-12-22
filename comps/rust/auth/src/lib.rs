#![doc = include_str!("../README.md")]

#[cfg(feature = "confirm")]
pub mod confirm;
#[cfg(feature = "rbac")]
pub mod rbac;

#[cfg(any(feature = "confirm", feature = "rbac"))]
mod transport;

#[cfg(any(feature = "confirm", feature = "rbac"))]
use std::time::{SystemTime, UNIX_EPOCH};

/// Supplies Unix time in seconds where expiry is part of the protocol.
#[cfg(any(feature = "confirm", feature = "rbac"))]
pub type Clock = fn() -> u64;

#[cfg(any(feature = "confirm", feature = "rbac"))]
fn system_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
