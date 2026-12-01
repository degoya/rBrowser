use serde_json::json;

use super::*;
use crate::{CoreToShell, ShellToCore, parse_request};

fn state() -> CefRuntimeState {
    CefRuntimeState {
        supported: true,
        expected: "158.0.6+g23f1736+chromium-158.0.8127.89".to_owned(),
        running: CefRuntimeKind::Bundled,
        running_path: None,
        path: Some("C:/cef/cef_binary_158.0.6_windows64".to_owned()),
        problem: None,
        sha256: Some("ab".repeat(32)),
        confirmed: false,
    }
}

#[test]
fn the_requests_have_their_wire_names() {
    assert_eq!(
        parse_request(r#"{"type":"getCefRuntime"}"#).expect("parses"),
        ShellToCore::GetCefRuntime
    );
    assert_eq!(
        parse_request(r#"{"type":"confirmCefRuntime","path":"C:/cef","sha256":"abcd"}"#)
            .expect("parses"),
        ShellToCore::ConfirmCefRuntime {
            path: "C:/cef".to_owned(),
            sha256: "abcd".to_owned(),
        }
    );
}

#[test]
fn the_state_reads_back_with_camel_case_names() {
    let answer = CoreToShell::CefRuntime(state());
    let json = serde_json::to_value(&answer).expect("json");
    assert_eq!(
        json,
        json!({
            "type": "cefRuntime",
            "supported": true,
            "expected": "158.0.6+g23f1736+chromium-158.0.8127.89",
            "running": "bundled",
            "path": "C:/cef/cef_binary_158.0.6_windows64",
            "sha256": "ab".repeat(32),
            "confirmed": false,
        })
    );
    let back: CoreToShell = serde_json::from_value(json).expect("reads back");
    assert_eq!(back, answer);
}

#[test]
fn a_problem_carries_its_text_key_and_arguments() {
    let mut refused = state();
    refused.sha256 = None;
    refused.running = CefRuntimeKind::Own;
    refused.running_path = Some("C:/cef/old".to_owned());
    refused.problem = Some(CefRuntimeProblem::new(
        "cefruntime.problem.version",
        &[("expected", "158.0.6"), ("found", "157.0.1")],
    ));
    let json = serde_json::to_value(CoreToShell::CefRuntime(refused)).expect("json");
    assert_eq!(json["running"], "own");
    assert_eq!(json["runningPath"], "C:/cef/old");
    assert_eq!(
        json["problem"],
        json!({
            "key": "cefruntime.problem.version",
            "args": { "expected": "158.0.6", "found": "157.0.1" }
        })
    );
    assert!(json.get("sha256").is_none());
}
