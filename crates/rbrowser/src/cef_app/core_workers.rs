//! The worker count of the core runtime (RB-090-35), the tokio runtime `rb-core` that carries
//! config, the view manager, the CDP fan-out, the sync replay queues, MCP and the watchers. It is
//! fixed when the app starts, no setting (owner, 2026-12-10: an implementation detail): half the
//! cores, at least [`MIN`] - the two the runtime always had - and at most [`MAX`], because its
//! work is mostly waiting on the pipe, the sidecar and sockets, and the cores belong to the
//! browser's renderer and GPU processes first. The plugins' calls run on a pool of their own
//! (`rb_plugin_host`'s call pool), and a full CDP pipe blocks its writer thread, not a worker.

use std::num::NonZeroUsize;

/// The fewest workers of the core runtime.
pub const MIN: usize = 2;
/// The most workers of the core runtime.
pub const MAX: usize = 4;

/// The core runtime's worker count on a machine with `cores` cores.
pub fn workers(cores: usize) -> usize {
    (cores / 2).clamp(MIN, MAX)
}

/// The core runtime's worker count on this machine.
pub fn here() -> usize {
    workers(std::thread::available_parallelism().map_or(MIN, NonZeroUsize::get))
}

#[cfg(test)]
#[path = "core_workers_tests.rs"]
mod tests;
