//! When a client last reached the server (RB-091-09): every `/mcp` request that passed the
//! token's check counts, so the MCP setup's "Check connection" can say whether a client is
//! connected - the time and a count, never who or what it asked, never a token.
//!
//! Beside it the last [`MAX_RUNS`] script runs (RB-110-21 criterion 8, RB-100-69): each
//! `script_run` or saved `script_<name>` as one entry with its duration, outcome and inner calls,
//! which the same check shows. Only tool names, durations and codes ([`run_log`]): never
//! arguments, answers or messages.
//!
//! [`run_log`]: crate::scripts::run_log

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use crate::scripts::run_log::InnerCall;

/// The most script runs kept; an older one gives way.
pub const MAX_RUNS: usize = 20;

/// One script run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptRun {
    /// `script_run` or the saved script's `script_<name>`.
    pub tool: String,
    /// When it ended.
    pub at: SystemTime,
    /// How long it ran.
    pub duration: Duration,
    /// `ok` or the code of its failure.
    pub outcome: String,
    /// Its inner calls, in the order they ended.
    pub calls: Vec<InnerCall>,
    /// How many more inner calls it made than `calls` names.
    pub more: usize,
}

/// The requests a server took since it started.
#[derive(Debug, Default)]
pub struct Activity {
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    last: Option<SystemTime>,
    calls: u64,
    /// The newest run first.
    runs: VecDeque<ScriptRun>,
}

impl Activity {
    /// No request yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(State {
                last: None,
                calls: 0,
                runs: VecDeque::new(),
            }),
        }
    }

    /// A request passed the checks at `at`.
    pub fn record(&self, at: SystemTime) {
        let mut state = self.locked();
        state.last = Some(state.last.map_or(at, |last| last.max(at)));
        state.calls = state.calls.saturating_add(1);
    }

    /// A script ran; its inner calls counted as requests already.
    pub fn record_run(&self, run: ScriptRun) {
        let mut state = self.locked();
        state.runs.push_front(run);
        state.runs.truncate(MAX_RUNS);
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        rb_util::lock(&self.state)
    }

    /// The server started again: nothing reached it yet.
    pub fn reset(&self) {
        *self.locked() = State::default();
    }

    /// How long ago the last request came, seen at `now` (zero for a clock that went back),
    /// and how many came; `None` before the first.
    #[must_use]
    pub fn since_last(&self, now: SystemTime) -> (Option<Duration>, u64) {
        let state = self.locked();
        let ago = state
            .last
            .map(|last| now.duration_since(last).unwrap_or(Duration::ZERO));
        (ago, state.calls)
    }

    /// The last script runs, the newest first.
    #[must_use]
    pub fn runs(&self) -> Vec<ScriptRun> {
        self.locked().runs.iter().cloned().collect()
    }
}

/// The server of this process.
pub static SERVER: Activity = Activity::new();

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
