//! The one evaluation of a Firefox replay in the view's sandbox before its input, or in place of
//! it (RB-100-32), as Chromium's prologue (`rbrowser::replay::prologue`, RB-020-03):
//!
//! 1. the **echo marker** `replay { ms }`, so the view's agent captures nothing the replay
//!    causes - a view without an agent still replays its keys;
//! 2. the agent's **command**, when the event has one: `resolve` for the input that follows,
//!    or the replay itself (`scroll`, `apply`, `focus`);
//! 3. with `block_submit`, the **submit guard** ([`BLOCK_SUBMIT`]) - only when the command found
//!    its target (`ok`) or there is none (`done`): a click that replays nothing must not stop a
//!    submit the person makes in that view. The input follows the evaluation, so the guard is
//!    still in place before it.
//!
//! One `script.evaluate` where there were up to three, each a round trip into Firefox's content
//! process: the view replays its queue one event after the other, so every round trip of one
//! event delays every event behind it (a wheel and its scroll were five, now three with the
//! wheel's action). On the Linux runner under Xvfb those round trips were the cause of K11's
//! Firefox p95 of 2.5 s; with the one evaluation it is 11 ms (RB-100-32). Every value goes in as a JSON literal, so nothing in it can break out of the
//! expression.

use rb_sync::{AGENT_GLOBAL, AgentCommand, CommandResult};
use serde_json::json;

use super::agent::BLOCK_SUBMIT;
use crate::client::BidiClient;
use crate::error::BidiError;
use crate::script::{evaluate, string_result};

/// The prologue's expression: `marker_ms` for the echo marker, then `command`, then `block_ms`
/// for the submit guard (`None` without one) when the command answered `ok` or `done`; it
/// answers the command's result as JSON, `done` without a command.
pub fn expression(
    marker_ms: u32,
    block_ms: Option<u32>,
    command: Option<&AgentCommand>,
) -> Result<String, BidiError> {
    let marker = json_of(&AgentCommand::Replay { ms: marker_ms })?;
    let guard = match block_ms {
        Some(ms) => format!(
            "if(r.status==='ok'||r.status==='done'){{((d)=>{{{BLOCK_SUBMIT}}})({});}}",
            json!({ "ms": ms })
        ),
        None => String::new(),
    };
    let answer = match command {
        Some(command) => format!("run({})", json_of(command)?),
        None => "{status:'done'}".to_owned(),
    };
    Ok(format!(
        "(()=>{{const run=(c)=>globalThis.{AGENT_GLOBAL}.command(c);\
         try{{run({marker});}}catch(e){{}}\
         const r={answer};\
         {guard}\
         return JSON.stringify(r);}})()"
    ))
}

/// Runs the prologue in the top frame of `context`; the agent's answer to `command` (`done`
/// without one). A missing agent fails a command, never the marker alone.
pub async fn run(
    client: &BidiClient,
    context: &str,
    marker_ms: u32,
    block_ms: Option<u32>,
    command: Option<&AgentCommand>,
) -> Result<CommandResult, BidiError> {
    let expression = expression(marker_ms, block_ms, command)?;
    let answer = client.send(evaluate(context, true, &expression)).await?;
    let text = string_result(&answer)?;
    serde_json::from_str(&text).map_err(|_| BidiError::Protocol {
        method: "script.evaluate".to_owned(),
        reason: "the agent's answer is not a command result".to_owned(),
    })
}

fn json_of(command: &AgentCommand) -> Result<String, BidiError> {
    serde_json::to_string(command).map_err(|_| BidiError::Protocol {
        method: "script.evaluate".to_owned(),
        reason: "the command cannot be written as JSON".to_owned(),
    })
}

#[cfg(test)]
#[path = "prologue_tests.rs"]
mod tests;
