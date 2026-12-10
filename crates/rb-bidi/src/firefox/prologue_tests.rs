use rb_sync::{AgentCommand, CommandResult, ElementTarget};
use serde_json::json;

use super::*;
use crate::client::DEFAULT_TIMEOUT;
use crate::testing::FakeFirefox;

fn target() -> ElementTarget {
    serde_json::from_value(
        json!({ "element": { "kind": "css", "path": "#go" }, "offset": { "x": 0.5, "y": 0.5 } }),
    )
    .expect("target")
}

fn resolve() -> AgentCommand {
    AgentCommand::Resolve { target: target() }
}

/// The order the replay needs: the marker first (nothing the replay causes is captured), the
/// command, then the guard - only when the command found its target, and still before the
/// replayed click's input, which follows the evaluation.
#[test]
fn the_marker_comes_first_then_the_command_then_the_guard() {
    let text = expression(500, Some(1000), Some(&resolve())).expect("expression");
    let marker = text.find("\"cmd\":\"replay\"").expect("the marker");
    let command = text.find("\"cmd\":\"resolve\"").expect("the command");
    let guard = text.find("addEventListener('submit'").expect("the guard");
    assert!(marker < command && command < guard, "{text}");
    assert!(text.contains("{\"cmd\":\"replay\",\"ms\":500}"), "{text}");
    assert!(text.contains("({\"ms\":1000})"), "{text}");
}

/// A click whose target is not found sets no guard: a submit the person makes in that view in
/// the next second still goes through.
#[test]
fn the_guard_waits_for_a_found_target() {
    let text = expression(500, Some(1000), Some(&resolve())).expect("expression");
    let condition = text
        .find("if(r.status==='ok'||r.status==='done')")
        .expect("the condition");
    let guard = text.find("addEventListener('submit'").expect("the guard");
    assert!(condition < guard, "{text}");
}

#[test]
fn without_a_guard_or_a_command_only_the_marker_runs() {
    let text = expression(500, None, None).expect("expression");
    assert!(text.contains("\"cmd\":\"replay\""), "{text}");
    assert!(!text.contains("submit"), "{text}");
    assert!(
        text.contains("const r={status:'done'};return JSON.stringify(r);"),
        "{text}"
    );
}

/// A view without an agent still replays its keys: the marker's failure is caught, a command's
/// is not (the target cannot be found without the agent).
#[test]
fn only_the_marker_may_miss_the_agent() {
    let text = expression(500, None, Some(&resolve())).expect("expression");
    let caught = text.find("try{run(").expect("the marker in a try");
    let command = text.find("const r=run(").expect("the command outside it");
    assert!(caught < command, "{text}");
}

/// Nothing in a target breaks out of the expression: it goes in as a JSON literal.
#[test]
fn a_target_goes_in_as_a_json_literal() {
    let target: ElementTarget = serde_json::from_value(
        json!({ "element": { "kind": "css", "path": "x');alert(1);('" }, "offset": { "x": 0.5, "y": 0.5 } }),
    )
    .expect("target");
    let text = expression(500, None, Some(&AgentCommand::Resolve { target })).expect("expression");
    assert!(text.contains("\"path\":\"x');alert(1);('\""), "{text}");
}

#[tokio::test]
async fn the_prologue_is_one_evaluation_in_the_sandbox() {
    let fake = FakeFirefox::start().await;
    let client = BidiClient::connect(&fake.endpoint(), DEFAULT_TIMEOUT)
        .await
        .expect("connect");
    let answer = run(&client, "ctx-1", 500, Some(1000), Some(&resolve()))
        .await
        .expect("answer");
    assert!(matches!(answer, CommandResult::Ok { .. }), "{answer:?}");
    let calls = fake.calls("script.evaluate");
    assert_eq!(calls.len(), 1, "one round trip");
    assert_eq!(calls[0]["target"]["context"], "ctx-1");
    assert!(calls[0]["target"]["sandbox"].is_string());

    fake.answer_agent(json!({ "status": "not_found" }));
    let answer = run(&client, "ctx-1", 500, None, Some(&resolve()))
        .await
        .expect("answer");
    assert_eq!(answer, CommandResult::NotFound);
}
