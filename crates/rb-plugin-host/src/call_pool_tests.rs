use std::sync::mpsc;
use std::time::Duration;

use rb_plugin_types::codes;

use super::*;

/// How long a test waits for what must happen before it gives up: a give-up deadline, not a
/// bound on the logic.
const GIVE_UP: Duration = Duration::from_secs(30);

#[test]
fn the_pool_grows_with_the_cores_between_its_floor_and_its_cap() {
    let counts: Vec<usize> = [1, 2, 4, 8, 12, 16, 64].into_iter().map(workers).collect();
    assert_eq!(counts, [2, 2, 2, 2, 3, 4, 4]);
}

#[tokio::test]
async fn a_call_runs_on_the_pools_threads() {
    let thread = run(async { std::thread::current().name().map(str::to_owned) })
        .await
        .expect("the pool answers");
    assert_eq!(thread.as_deref(), Some("rb-plugin"));
}

/// A call that holds its thread - plugin code between two yields, a host function that blocks -
/// leaves its caller's runtime free: on this one-thread runtime, the caller's "core worker", the
/// task that opens the gate runs while the call waits for it.
#[tokio::test]
async fn a_call_holding_its_thread_leaves_the_callers_tasks_running() {
    let (open, gate) = mpsc::channel::<()>();
    let opener = tokio::spawn(async move {
        let _ = open.send(());
    });
    let opened = run(async move { gate.recv_timeout(GIVE_UP).is_ok() })
        .await
        .expect("the pool answers");
    assert!(
        opened,
        "the caller's task ran while the call held its thread"
    );
    opener.await.expect("the opener ran");
}

/// Sends on its channel when dropped: the call's state is gone.
struct Ended(Option<tokio::sync::oneshot::Sender<()>>);

impl Drop for Ended {
    fn drop(&mut self) {
        if let Some(ended) = self.0.take() {
            let _ = ended.send(());
        }
    }
}

/// A caller that gives up its wait (a page request past its time, a cancelled check run) ends
/// the call: nothing keeps running on the pool.
#[tokio::test]
async fn a_wait_given_up_ends_the_call() {
    let (started_tx, started) = tokio::sync::oneshot::channel::<()>();
    let (ended_tx, ended) = tokio::sync::oneshot::channel::<()>();
    let call = run(async move {
        let _ended = Ended(Some(ended_tx));
        let _ = started_tx.send(());
        std::future::pending::<()>().await;
    });
    tokio::select! {
        _ = call => panic!("a pending call never answers"),
        _ = started => {}
    }
    let _ = tokio::time::timeout(GIVE_UP, ended)
        .await
        .expect("the call was ended when its wait was dropped");
}

fn host_bug() -> u32 {
    panic!("a host bug in a plugin call")
}

/// A panic in a call is the host's bug: the caller gets `plugins.error.host_failed`, its task
/// goes on.
#[tokio::test]
async fn a_call_that_panics_is_a_host_failure() {
    let failure = run(async { host_bug() })
        .await
        .expect_err("a panic is no answer");
    assert_eq!(failure.code(), Some(codes::HOST_FAILED));
}
