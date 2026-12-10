use serde_json::json;

use super::*;
use crate::scripts::saved::{Head, SavedEntry};

fn head(description: &str) -> Head {
    Head {
        description: description.to_owned(),
        params: json!({ "type": "object", "properties": { "url": { "type": "string" } } }),
        read_only: false,
    }
}

fn entry(name: &str, head: Result<Head, String>) -> SavedEntry {
    SavedEntry {
        name: name.to_owned(),
        path: format!(".rbrowser/scripts/{name}.js"),
        head,
    }
}

/// `overflow_check.js` (valid), `navigate.js` (a core tool's name) and `broken.js` (a syntax
/// error), as the app's catalogue finds them.
fn three(enabled: bool, trusted: bool) -> SavedScripts {
    SavedScripts {
        enabled,
        trusted,
        entries: vec![
            entry(
                "broken",
                Err("script.syntax: unexpected token (line 2)".to_owned()),
            ),
            entry("navigate", Ok(head("Shadows a core tool."))),
            entry(
                "overflow_check",
                Ok(head("SECRET-DESCRIPTION of the views.")),
            ),
        ],
    }
}

fn plugin(name: &str) -> PluginToolInfo {
    PluginToolInfo {
        name: name.to_owned(),
        description: "A plugin tool.".to_owned(),
        input_schema: json!({ "type": "object" }),
    }
}

#[test]
fn a_trusted_workspace_with_code_mode_lists_offered_conflict_and_invalid_with_its_reason() {
    let listed = list(&three(true, true), &[]);
    assert_eq!(
        serde_json::to_value(&listed).expect("serialises"),
        json!([
            { "name": "broken", "path": ".rbrowser/scripts/broken.js", "state": "invalid",
              "reason": "script.syntax: unexpected token (line 2)" },
            { "name": "navigate", "path": ".rbrowser/scripts/navigate.js", "state": "conflict",
              "tool": "navigate" },
            { "name": "overflow_check", "path": ".rbrowser/scripts/overflow_check.js",
              "state": "offered" }
        ])
    );
}

#[test]
fn an_untrusted_workspace_names_files_and_states_only_never_a_head_or_a_reason() {
    let listed = list(&three(true, false), &[]);
    let states: Vec<(&str, State)> = listed
        .iter()
        .map(|entry| (entry.name.as_str(), entry.state))
        .collect();
    assert_eq!(
        states,
        [
            ("broken", State::Invalid),
            ("navigate", State::Conflict),
            ("overflow_check", State::Untrusted),
        ]
    );
    let text = serde_json::to_string(&listed).expect("serialises");
    assert!(!text.contains("SECRET-DESCRIPTION"), "{text}");
    assert!(!text.contains("properties"), "{text}");
    assert!(!text.contains("unexpected token"), "{text}");
    assert!(listed.iter().all(|entry| entry.reason.is_none()));
}

#[test]
fn with_code_mode_off_a_valid_script_is_disabled() {
    let listed = list(&three(false, true), &[]);
    assert_eq!(listed[2].state, State::Disabled);
    assert_eq!(listed[0].state, State::Invalid);
}

#[test]
fn a_plugin_tool_of_the_same_name_is_a_conflict_with_that_tool() {
    let listed = list(&three(true, true), &[plugin("script_overflow_check")]);
    assert_eq!(listed[2].state, State::Conflict);
    assert_eq!(listed[2].tool.as_deref(), Some("script_overflow_check"));
}

#[test]
fn a_long_reason_is_cut() {
    let saved = SavedScripts {
        enabled: true,
        trusted: true,
        entries: vec![entry("long", Err("x".repeat(MAX_REASON * 2)))],
    };
    let reason = list(&saved, &[])[0].reason.clone().expect("a reason");
    assert!(reason.chars().count() <= MAX_REASON, "{reason}");
}

#[test]
fn the_answer_carries_the_switches_beside_the_entries() {
    let answer = answer(&three(false, true), &[]);
    let wire = serde_json::to_value(&answer).expect("serialises");
    assert_eq!(wire["enabled"], false);
    assert_eq!(wire["trusted"], true);
    assert_eq!(wire["scripts"].as_array().map(Vec::len), Some(3));
}
