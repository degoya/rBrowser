//! One log entry per script run (RB-110-21): `script_run` or a saved script's `script_<name>`,
//! its duration, its outcome (`ok` or the failure's code) and its inner calls beneath it - each
//! tool with its duration and outcome - so the masked app log shows a run as one entry, not as
//! scattered calls. Only names, durations and codes: never arguments, answers or messages, which
//! may hold page text or secrets. The inner calls still count one by one as requests of the
//! server ([`crate::activity`]); the run itself is kept there too, as one entry the MCP setup's
//! "Check connection" shows with its inner calls (RB-100-69); a run refused before the engine
//! started is an entry too ([`refused_run`]).

use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use rmcp::model::CallToolResult;
use serde_json::Value;

use crate::activity::{Activity, ScriptRun};

/// The most inner calls one entry names; the rest are counted.
pub const MAX_LOGGED: usize = 50;

/// One inner call of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InnerCall {
    /// The tool the script called.
    pub tool: String,
    /// How long the call took, the bridge's checks included.
    pub duration: Duration,
    /// `None` when it answered, else the refusal's code.
    pub code: Option<String>,
}

/// The inner calls of one run, in the order they ended.
#[derive(Debug, Default)]
pub struct InnerCalls {
    state: Mutex<(Vec<InnerCall>, usize)>,
}

impl InnerCalls {
    /// Notes a call of `tool` that took `duration` and gave `result` (a refusal is the engine's
    /// JSON, [`super::bridge::refusal`]).
    pub fn note(&self, tool: &str, duration: Duration, result: &Result<String, String>) {
        let mut state = rb_util::lock(&self.state);
        if state.0.len() >= MAX_LOGGED {
            state.1 = state.1.saturating_add(1);
            return;
        }
        state.0.push(InnerCall {
            tool: tool.to_owned(),
            duration,
            code: result
                .as_ref()
                .err()
                .map(|refusal| code_of_refusal(refusal)),
        });
    }

    /// The calls noted and how many more were not.
    #[must_use]
    pub fn taken(&self) -> (Vec<InnerCall>, usize) {
        rb_util::lock(&self.state).clone()
    }
}

/// The code of a refusal as the bridge writes it, `tool.failed` without one.
#[must_use]
pub fn code_of_refusal(refusal: &str) -> String {
    serde_json::from_str::<Value>(refusal)
        .ok()
        .and_then(|body| body["code"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "tool.failed".to_owned())
}

/// `ok`, or the code of a failed run's answer.
#[must_use]
pub fn outcome(result: &CallToolResult) -> String {
    let wire = serde_json::to_value(result).unwrap_or(Value::Null);
    if !wire["isError"].as_bool().unwrap_or(false) {
        return "ok".to_owned();
    }
    let text = wire["content"][0]["text"].as_str().unwrap_or_default();
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|body| body["code"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "tool.failed".to_owned())
}

/// The inner calls in one line: `navigate 120ms ok, evaluate 3ms evaluate.disabled, +4 more`;
/// `none` without any.
#[must_use]
pub fn inner_line(calls: &[InnerCall], more: usize) -> String {
    if calls.is_empty() && more == 0 {
        return "none".to_owned();
    }
    let mut parts: Vec<String> = calls
        .iter()
        .map(|call| {
            format!(
                "{} {}ms {}",
                call.tool,
                call.duration.as_millis(),
                call.code.as_deref().unwrap_or("ok")
            )
        })
        .collect();
    if more > 0 {
        parts.push(format!("+{more} more"));
    }
    parts.join(", ")
}

/// Writes the run's entry: `tool`, its `duration`, its answer's outcome, its inner calls - into
/// the log and into the server's activity record ([`crate::activity::SERVER`]).
pub fn record(tool: &str, duration: Duration, result: &CallToolResult, inner: &InnerCalls) {
    record_in(&crate::activity::SERVER, tool, duration, result, inner);
}

/// [`record`] into `activity`.
pub fn record_in(
    activity: &Activity,
    tool: &str,
    duration: Duration,
    result: &CallToolResult,
    inner: &InnerCalls,
) {
    let (calls, more) = inner.taken();
    let outcome = outcome(result);
    tracing::info!(
        tool,
        duration_ms = u64::try_from(duration.as_millis()).unwrap_or(u64::MAX),
        outcome = %outcome,
        calls = calls.len().saturating_add(more),
        inner = %inner_line(&calls, more),
        "an MCP script ran"
    );
    activity.record_run(ScriptRun {
        tool: tool.to_owned(),
        at: SystemTime::now(),
        duration,
        outcome,
        calls,
        more,
    });
}

/// A run of `tool` refused before the engine started - code mode off, arguments refused, no
/// engine, a saved script untrusted or unknown: one entry with the refusal's code as its outcome
/// and no inner calls, as any run ([`record`]). Hands `refusal` back.
#[must_use]
pub fn refused_run(tool: &str, refusal: CallToolResult) -> CallToolResult {
    refused_run_in(&crate::activity::SERVER, tool, refusal)
}

/// [`refused_run`] into `activity`.
#[must_use]
pub fn refused_run_in(activity: &Activity, tool: &str, refusal: CallToolResult) -> CallToolResult {
    record_in(
        activity,
        tool,
        Duration::ZERO,
        &refusal,
        &InnerCalls::default(),
    );
    refusal
}

#[cfg(test)]
#[path = "run_log_tests.rs"]
mod tests;
