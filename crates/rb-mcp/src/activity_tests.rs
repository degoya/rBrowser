use std::time::{Duration, SystemTime};

use super::{Activity, MAX_RUNS, ScriptRun};
use crate::scripts::run_log::InnerCall;

#[test]
fn nothing_reached_a_new_server() {
    let activity = Activity::new();
    assert_eq!(activity.since_last(SystemTime::now()), (None, 0));
}

#[test]
fn the_last_request_and_the_count_are_kept_until_a_restart() {
    let activity = Activity::new();
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    activity.record(start);
    activity.record(start + Duration::from_secs(5));
    let (ago, calls) = activity.since_last(start + Duration::from_secs(12));
    assert_eq!(ago, Some(Duration::from_secs(7)));
    assert_eq!(calls, 2);
    activity.reset();
    assert_eq!(activity.since_last(start), (None, 0));
}

#[test]
fn a_clock_that_went_back_says_just_now() {
    let activity = Activity::new();
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    activity.record(at);
    // An older record never moves the last request back.
    activity.record(at - Duration::from_secs(60));
    let (ago, calls) = activity.since_last(at - Duration::from_secs(30));
    assert_eq!(ago, Some(Duration::ZERO));
    assert_eq!(calls, 2);
}

fn run(tool: &str, at: SystemTime) -> ScriptRun {
    ScriptRun {
        tool: tool.to_owned(),
        at,
        duration: Duration::from_millis(1_250),
        outcome: "ok".to_owned(),
        calls: vec![InnerCall {
            tool: "navigate".to_owned(),
            duration: Duration::from_millis(900),
            code: None,
        }],
        more: 0,
    }
}

#[test]
fn a_script_run_is_one_entry_newest_first_until_a_restart() {
    let activity = Activity::new();
    assert!(activity.runs().is_empty());
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    activity.record_run(run("script_run", at));
    activity.record_run(run("script_overflow_check", at + Duration::from_secs(3)));
    let runs = activity.runs();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].tool, "script_overflow_check");
    assert_eq!(runs[1].tool, "script_run");
    assert_eq!(runs[1].calls[0].tool, "navigate");
    // A run is no request of its own: the count stays the server's.
    assert_eq!(activity.since_last(at), (None, 0));
    activity.reset();
    assert!(activity.runs().is_empty());
}

#[test]
fn only_the_newest_runs_are_kept() {
    let activity = Activity::new();
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    for index in 0..(MAX_RUNS + 5) {
        activity.record_run(run(&format!("script_{index}"), at));
    }
    let runs = activity.runs();
    assert_eq!(runs.len(), MAX_RUNS);
    assert_eq!(runs[0].tool, format!("script_{}", MAX_RUNS + 4));
    assert_eq!(runs[MAX_RUNS - 1].tool, "script_5");
}
