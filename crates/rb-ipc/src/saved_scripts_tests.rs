use serde_json::json;

use super::*;
use crate::{CoreToShell, ShellToCore, parse_request};

#[test]
fn watch_and_unwatch_read_under_saved_scripts_with_their_number() {
    let watch = parse_request(r#"{"type":"savedScripts","request":{"op":"watch","requestId":3}}"#)
        .expect("parses");
    assert_eq!(
        watch,
        ShellToCore::SavedScripts {
            request: SavedScriptsRequest::Watch { request_id: 3 },
        }
    );
    let unwatch =
        parse_request(r#"{"type":"savedScripts","request":{"op":"unwatch","requestId":3}}"#)
            .expect("parses");
    assert_eq!(
        unwatch,
        ShellToCore::SavedScripts {
            request: SavedScriptsRequest::Unwatch { request_id: 3 },
        }
    );
    assert_eq!(
        SavedScriptsRequest::Unwatch { request_id: 3 }.request_id(),
        3
    );
    assert!(
        parse_request(r#"{"type":"savedScripts","request":{"op":"trust","requestId":3}}"#).is_err(),
        "the list grants nothing"
    );
}

#[test]
fn the_list_writes_each_state_in_camel_case_and_leaves_out_what_is_absent() {
    let list = CoreToShell::SavedScripts {
        answer: SavedScriptsList {
            request_id: 3,
            enabled: true,
            trusted: true,
            dir: ".rbrowser/scripts".to_owned(),
            bad_dir: false,
            scripts: vec![
                SavedScriptEntry {
                    name: "broken".to_owned(),
                    path: ".rbrowser/scripts/broken.js".to_owned(),
                    state: SavedScriptState::Invalid,
                    reason: Some("script.syntax: unexpected token (line 2)".to_owned()),
                    tool: None,
                },
                SavedScriptEntry {
                    name: "navigate".to_owned(),
                    path: ".rbrowser/scripts/navigate.js".to_owned(),
                    state: SavedScriptState::Conflict,
                    reason: None,
                    tool: Some("navigate".to_owned()),
                },
                SavedScriptEntry {
                    name: "overflow_check".to_owned(),
                    path: ".rbrowser/scripts/overflow_check.js".to_owned(),
                    state: SavedScriptState::Offered,
                    reason: None,
                    tool: None,
                },
            ],
        },
    };
    let written = serde_json::to_value(&list).expect("serialises");
    assert_eq!(
        written,
        json!({
            "type": "savedScripts",
            "answer": {
                "requestId": 3,
                "enabled": true,
                "trusted": true,
                "dir": ".rbrowser/scripts",
                "scripts": [
                    { "name": "broken", "path": ".rbrowser/scripts/broken.js", "state": "invalid",
                      "reason": "script.syntax: unexpected token (line 2)" },
                    { "name": "navigate", "path": ".rbrowser/scripts/navigate.js",
                      "state": "conflict", "tool": "navigate" },
                    { "name": "overflow_check", "path": ".rbrowser/scripts/overflow_check.js",
                      "state": "offered" }
                ]
            }
        })
    );
    let back: CoreToShell = serde_json::from_value(written).expect("reads back");
    assert_eq!(back, list);
}

#[test]
fn a_bad_folder_is_named_and_the_other_states_read() {
    let list: SavedScriptsList = serde_json::from_value(json!({
        "requestId": 1, "enabled": false, "trusted": false, "dir": "../elsewhere",
        "badDir": true, "scripts": [
            { "name": "a", "path": "a.js", "state": "disabled" },
            { "name": "b", "path": "b.js", "state": "untrusted" }
        ]
    }))
    .expect("reads");
    assert!(list.bad_dir);
    assert_eq!(list.scripts[0].state, SavedScriptState::Disabled);
    assert_eq!(list.scripts[1].state, SavedScriptState::Untrusted);
}
