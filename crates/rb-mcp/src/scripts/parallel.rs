//! The tool calls a script started at once (RB-110-21): `await Promise.all([rb.a(), rb.b()])`
//! reaches the host as one batch, which runs here - every call through the bridge as a single
//! one would (its guards, `mcp.scripts.maxCalls` counting each), at most [`MAX_PARALLEL_CALLS`]
//! at a time, the rest waiting their turn - and answers in the order of the calls, not of their
//! end.

use std::future::Future;
use std::pin::Pin;
use std::task::Poll;

use tokio::sync::Semaphore;

use super::ScriptTools;

/// How many tool calls of one script run at once: as many views as rBrowser keeps fluid
/// (AGENTS.md, "up to 8 views"), so a call per view runs at once and no more.
pub const MAX_PARALLEL_CALLS: usize = 8;

/// Runs `calls` (tool, arguments) through `tools`, at most [`MAX_PARALLEL_CALLS`] at a time; the
/// answers in the order of `calls`.
pub async fn call_all<T: ScriptTools + ?Sized>(
    tools: &T,
    calls: Vec<(String, String)>,
) -> Vec<Result<String, String>> {
    let turns = Semaphore::new(MAX_PARALLEL_CALLS);
    let turns = &turns;
    let running = calls.iter().map(|(tool, arguments)| async move {
        // The semaphore is never closed; a turn is always granted in the end, first come first.
        let _turn = turns.acquire().await.ok();
        tools.call(tool, arguments).await
    });
    join_all(running.collect()).await
}

/// Polls every one of `futures` until all are done; their outputs in their order.
async fn join_all<F: Future>(futures: Vec<F>) -> Vec<F::Output> {
    let mut futures: Vec<Pin<Box<F>>> = futures.into_iter().map(Box::pin).collect();
    let mut outputs: Vec<Option<F::Output>> = futures.iter().map(|_| None).collect();
    std::future::poll_fn(|context| {
        let mut waiting = false;
        for (future, output) in futures.iter_mut().zip(outputs.iter_mut()) {
            if output.is_some() {
                continue;
            }
            match future.as_mut().poll(context) {
                Poll::Ready(value) => *output = Some(value),
                Poll::Pending => waiting = true,
            }
        }
        if waiting {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await;
    outputs.into_iter().flatten().collect()
}

#[cfg(test)]
#[path = "parallel_tests.rs"]
mod tests;
