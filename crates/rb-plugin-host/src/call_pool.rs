//! The plugin call pool (RB-090-35): every call of a plugin's component - its WebAssembly and the
//! host functions it reaches - runs on a tokio runtime of its own, not on its caller's. The
//! caller, in the app mostly a worker of the core runtime that also carries the CDP fan-out, the
//! sync replay and MCP, only waits: a plugin computing between two epoch yields, or blocked in a
//! host function, holds a pool thread and never a core worker.
//!
//! The pool is made at the first call and lives as long as the process. Its size is fixed, no
//! setting (owner, 2026-12-10: an implementation detail): a quarter of the cores, at least
//! [`MIN_WORKERS`], so one long call leaves another plugin a thread, at most [`MAX_WORKERS`],
//! since one plugin's calls are held to its `limits.max_concurrent` and the browser's own
//! processes need the cores more. When the pool cannot start, a call runs on its caller's runtime
//! as before, with an error in the log.
//!
//! Dropping the wait cancels the call: a caller that gives up (a page request past its time, a
//! cancelled check run) leaves nothing running on the pool.

use std::future::Future;
use std::num::NonZeroUsize;
use std::sync::OnceLock;

use rb_plugin_types::Failure;
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;
use tracing::Instrument as _;

use crate::failure;

/// The fewest threads of the pool.
pub(crate) const MIN_WORKERS: usize = 2;
/// The most threads of the pool.
pub(crate) const MAX_WORKERS: usize = 4;
/// The name of the pool's threads.
const THREAD_NAME: &str = "rb-plugin";

/// The pool; `None` when it could not start.
static POOL: OnceLock<Option<Runtime>> = OnceLock::new();

/// The pool's thread count on a machine with `cores` cores.
pub(crate) fn workers(cores: usize) -> usize {
    (cores / 4).clamp(MIN_WORKERS, MAX_WORKERS)
}

fn pool() -> Option<&'static Runtime> {
    POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
        Builder::new_multi_thread()
            .worker_threads(workers(cores))
            .thread_name(THREAD_NAME)
            .enable_all()
            .build()
            .inspect_err(|error| {
                tracing::error!(
                    %error,
                    "the plugin call pool cannot start; plugin calls run on their callers' runtime"
                );
            })
            .ok()
    })
    .as_ref()
}

/// Runs `call` on the pool and waits for its output; dropping the wait cancels the call.
///
/// # Errors
///
/// `plugins.error.host_failed` when the call panicked - a bug of the host, logged - or the pool
/// went away under it.
pub(crate) async fn run<F>(call: F) -> Result<F::Output, Failure>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let Some(pool) = pool() else {
        return Ok(call.await);
    };
    // In the caller's span, so the call's log lines keep its context.
    let mut task = AbortOnDrop(pool.spawn(call.in_current_span()));
    (&mut task.0).await.map_err(failure::host_failed)
}

/// A task of the pool, cancelled when its waiter is dropped; a task that ended is not touched.
struct AbortOnDrop<T>(JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[cfg(test)]
#[path = "call_pool_tests.rs"]
mod tests;
