use std::ffi::OsStr;
use std::path::Path;

use rb_mcp::stdio::StdioError;
use serde_json::{Value, json};

use super::{auto_start_program, bridge, exit, exit_code};
use crate::layout::{Located, program_file_name};
use crate::project::Surroundings;

fn located(local: &Path) -> Located {
    Located {
        local: local.to_path_buf(),
        program: None,
        settings: None,
    }
}

#[test]
fn the_exit_codes_are_those_of_rbrowser_mcp() {
    assert_eq!(
        exit_code(&StdioError::NoInstance("any project".to_owned())),
        3
    );
    assert_eq!(exit_code(&StdioError::Several("a, b".to_owned())), 2);
    assert_eq!(
        exit_code(&StdioError::Io(std::io::Error::other("closed"))),
        1
    );
}

#[test]
fn a_missing_project_folder_ends_before_any_message() {
    let dir = tempfile::tempdir().expect("temp dir");
    let surroundings = Surroundings::new(dir.path(), false, None);
    let mut output = Vec::new();
    let code = bridge(
        Some(OsStr::new("gone")),
        &surroundings,
        &located(dir.path()),
        "{}\n".as_bytes(),
        &mut output,
    );
    assert_eq!(code, exit::NO_PROJECT);
    assert!(output.is_empty(), "stdout carries JSON-RPC alone");
}

/// Without an instance the client still connects and every call says what to do; when stdin
/// ends without one ever reached, the exit code is 3 (K7, as `rbrowser mcp`).
#[test]
fn without_an_instance_the_client_is_answered_and_the_exit_is_three() {
    let dir = tempfile::tempdir().expect("temp dir");
    let surroundings = Surroundings::new(dir.path(), false, None);
    let input = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call",
                "params": { "name": "views_list", "arguments": {} } }),
    ]
    .iter()
    .map(Value::to_string)
    .collect::<Vec<_>>()
    .join("\n");
    let mut output = Vec::new();
    let code = bridge(
        None,
        &surroundings,
        &located(dir.path()),
        input.as_bytes(),
        &mut output,
    );
    assert_eq!(code, exit::NO_INSTANCE);
    let lines: Vec<Value> = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("only JSON-RPC on stdout"))
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0]["result"]["capabilities"]["tools"].is_object());
    let message = lines[1]["error"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("no running rBrowser instance"),
        "{message}"
    );
}

/// `mcp.stdioAutoStart` starts only the program the manifest names, only when it exists and
/// only with the user's settings asking for it.
#[test]
fn the_auto_start_needs_the_setting_and_an_existing_program() {
    let dir = tempfile::tempdir().expect("temp dir");
    let program = dir.path().join(program_file_name(cfg!(windows)));
    let settings = dir.path().join("settings.json");
    let root = dir.path().join("site");
    let with = |program_exists: bool, text: &str| {
        if program_exists {
            std::fs::write(&program, b"program").expect("the program");
        } else {
            let _ = std::fs::remove_file(&program);
        }
        std::fs::write(&settings, text).expect("the settings");
        auto_start_program(
            &root,
            &Located {
                local: dir.path().to_path_buf(),
                program: Some(program.clone()),
                settings: Some(settings.clone()),
            },
        )
    };
    let on = r#"{ "mcp": { "enabled": true, "stdioAutoStart": true } }"#;
    assert_eq!(with(true, on), Some(program.clone()));
    assert_eq!(with(false, on), None, "no program to start");
    assert_eq!(
        with(true, r#"{ "mcp": { "enabled": true } }"#),
        None,
        "off by default"
    );
    assert_eq!(
        auto_start_program(&root, &located(dir.path())),
        None,
        "no manifest: nothing to start"
    );
}
