//! The helpers rBrowser's crates and first-party plugins used to carry a copy of each
//! (RB-080-28, the audit of charge 12): one definition, `std` only, built for the app and for a
//! plugin's wasm32 component alike.
//!
//! - [`fs`]: a file written whole or not at all; the symlink guard of a project path, a path as
//!   a person reads it (RB-100-42).
//! - [`hex`]: lower-case hex, two digits per byte.
//! - [`lock`], [`read_lock`], [`write_lock`], [`condvar_wait`], [`mutex_into_inner`]: a `Mutex`,
//!   `RwLock` or `Condvar` that takes over the data of a holder that panicked (RB-100-42).
//! - [`text`]: text cut to a length in characters, with or without `...`.
//! - [`url`]: the origin, host and authority of a URL, whether it is a web page; the percent
//!   coding, strict and tolerant (RB-100-42).
//! - [`time`]: milliseconds since the Unix epoch, the civil date of a day count (RB-100-42).
//! - [`json_pointer`]: the escape of one JSON pointer segment (RFC 6901).
//! - [`mask`]: the secrets of URLs and headers masked, one list of names (RB-080-37).
//! - [`win_name`]: a path segment as Windows reads it, an 8.3 short name; the one rule for a
//!   Windows device name, a plain file name and a WSL distribution name (RB-100-37).
//! - [`perf`]: timing counters with percentiles, kept in release builds (RB-090-32).
//! - [`program`]: the installed program's executable and folder, also from a copy (RB-100-11).

#![warn(unreachable_pub)]

pub mod fs;
mod hex;
pub mod json_pointer;
mod lock;
pub mod mask;
pub mod perf;
pub mod program;
pub mod text;
pub mod time;
pub mod url;
pub mod win_name;

pub use hex::hex;
pub use lock::{condvar_wait, lock, mutex_into_inner, read_lock, write_lock};
