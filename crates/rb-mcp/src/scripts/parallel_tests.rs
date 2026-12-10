use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;

use super::*;

/// Each call records its start, waits for a turn the test hands out, and answers its tool.
struct Gated {
    started: Mutex<Vec<String>>,
    running: Mutex<(usize, usize)>,
    release: Semaphore,
}

#[async_trait]
impl ScriptTools for Gated {
    async fn call(&self, tool: &str, _arguments: &str) -> Result<String, String> {
        rb_util::lock(&self.started).push(tool.to_owned());
        {
            let mut running = rb_util::lock(&self.running);
            running.0 += 1;
            running.1 = running.1.max(running.0);
        }
        let permit = self
            .release
            .acquire()
            .await
            .map_err(|_| "closed".to_owned())?;
        permit.forget();
        rb_util::lock(&self.running).0 -= 1;
        Ok(format!("\"{tool}\""))
    }
}

impl Default for Gated {
    fn default() -> Self {
        Self {
            started: Mutex::new(Vec::new()),
            running: Mutex::new((0, 0)),
            release: Semaphore::new(0),
        }
    }
}

impl Gated {
    fn started(&self) -> usize {
        rb_util::lock(&self.started).len()
    }

    fn most_at_once(&self) -> usize {
        rb_util::lock(&self.running).1
    }
}

/// Waits until `gated` has `count` calls started; a give-up deadline, no fixed sleep.
async fn until_started(gated: &Gated, count: usize) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while gated.started() < count {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the calls started");
}

fn calls(tools: &[&str]) -> Vec<(String, String)> {
    tools
        .iter()
        .map(|tool| ((*tool).to_owned(), "{}".to_owned()))
        .collect()
}

#[tokio::test]
async fn two_calls_of_one_batch_both_start_before_either_answers() {
    let gated = Arc::new(Gated::default());
    let batch = tokio::spawn({
        let gated = Arc::clone(&gated);
        async move { gated.call_batch(calls(&["a", "b"])).await }
    });
    until_started(&gated, 2).await;
    assert_eq!(*rb_util::lock(&gated.started), ["a", "b"]);
    assert!(!batch.is_finished(), "neither answered yet");
    gated.release.add_permits(2);
    let answers = batch.await.expect("the batch ends");
    assert_eq!(answers, [Ok("\"a\"".to_owned()), Ok("\"b\"".to_owned())]);
}

#[tokio::test]
async fn of_nine_calls_at_most_eight_run_at_once_and_the_answers_keep_their_order() {
    let gated = Arc::new(Gated::default());
    let tools = ["v1", "v2", "v3", "v4", "v5", "v6", "v7", "v8", "v9"];
    let batch = tokio::spawn({
        let gated = Arc::clone(&gated);
        async move { gated.call_batch(calls(&tools)).await }
    });
    until_started(&gated, MAX_PARALLEL_CALLS).await;
    // The ninth waits for a turn: one call ends, then it starts.
    gated.release.add_permits(1);
    until_started(&gated, 9).await;
    gated.release.add_permits(8);
    let answers = batch.await.expect("the batch ends");
    assert_eq!(gated.most_at_once(), MAX_PARALLEL_CALLS);
    let expected: Vec<Result<String, String>> =
        tools.iter().map(|tool| Ok(format!("\"{tool}\""))).collect();
    assert_eq!(answers, expected);
}

#[tokio::test]
async fn an_empty_batch_answers_nothing() {
    let gated = Gated::default();
    assert!(gated.call_batch(Vec::new()).await.is_empty());
}
