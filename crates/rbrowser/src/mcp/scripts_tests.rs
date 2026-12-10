use std::time::Duration;

use rb_commands::{CommandRegistry, Handler};
use rb_mcp::scripts::codes;

use super::*;
use crate::host::ui::recording::UiCall;

#[test]
fn the_command_sits_in_the_plugins_group_and_names_its_tool() {
    let defs = definitions().expect("a valid id");
    assert_eq!(defs.len(), 2);
    let def = &defs[0];
    assert_eq!(def.id.as_str(), RUN_SCRIPT);
    assert_eq!(def.group, Group::Plugins);
    let chords: Vec<String> = def
        .default_bindings
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(chords, ["Ctrl+Shift+Space X J"]);
    assert_eq!(def.mcp, McpCoverage::Covered(TOOL.to_owned()));
}

#[test]
fn open_scripts_folder_sits_beside_it_and_names_why_mcp_has_no_tool() {
    let defs = definitions().expect("a valid id");
    let def = defs
        .iter()
        .find(|def| def.id.as_str() == OPEN_FOLDER)
        .expect("defined");
    assert_eq!(def.group, Group::Plugins);
    assert_eq!(def.title_key, "commands.mcp.open_scripts_folder");
    let chords: Vec<String> = def
        .default_bindings
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(chords, ["Ctrl+Shift+Space X Y"]);
    assert!(matches!(&def.mcp, McpCoverage::Omitted(reason) if !reason.is_empty()));
}

#[test]
fn a_parse_failure_reads_as_one_line_with_the_files_line() {
    let failure = format!(
        r#"{{"code":"{}","name":"SyntaxError","message":"unexpected token","line":3}}"#,
        codes::SYNTAX
    );
    assert_eq!(
        syntax_reason(&failure),
        format!("{}: unexpected token (line 3)", codes::SYNTAX)
    );
    let without_line = format!(r#"{{"code":"{}","message":"bad"}}"#, codes::SYNTAX);
    assert_eq!(
        syntax_reason(&without_line),
        format!("{}: bad", codes::SYNTAX)
    );
    assert_eq!(syntax_reason("not json"), "not json");
}

#[test]
fn the_command_passes_the_registry_lint() {
    let mut registry = CommandRegistry::new();
    for def in definitions().expect("a valid id") {
        let handler: Handler = Arc::new(|_| Ok(Value::Null));
        registry.register(def, handler).expect("registered");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_command_opens_the_setting_and_runs_no_script() {
    let (core, ui) = super::super::tests::core_and_ui();
    core.run_command(RUN_SCRIPT, json!({})).expect("opens");
    assert!(ui.calls().iter().any(|call| matches!(
        call,
        UiCall::SettingsWindow(url) if url.contains(ENABLED_KEY)
    )));
}

#[test]
fn the_wait_for_a_turn_and_the_first_compile_count_against_the_runs_time() {
    // One deadline from the run's arrival, as rb-mcp's own timer starts then.
    let second = Duration::from_secs(1);
    assert_eq!(remaining(30 * second, 2 * second), Some(28 * second));
    assert_eq!(remaining(30 * second, 30 * second), None);
    assert_eq!(remaining(30 * second, 31 * second), None);
}

#[test]
fn the_sandboxs_stops_keep_their_meaning() {
    assert_eq!(stop_of(RunError::Timeout), ScriptStop::Timeout);
    assert_eq!(stop_of(RunError::OutOfMemory), ScriptStop::OutOfMemory);
    let failure = format!(r#"{{"code":"{}"}}"#, codes::SYNTAX);
    assert_eq!(
        stop_of(RunError::Script(failure.clone())),
        ScriptStop::Script(failure)
    );
    assert_eq!(
        stop_of(RunError::Engine("trap".to_owned())),
        ScriptStop::Engine("trap".to_owned())
    );
}

/// A project with its config and no scripts folder yet.
fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir_all(dir.path().join(".rbrowser")).expect("the folder");
    std::fs::write(
        dir.path().join(".rbrowser/config.json"),
        r#"{ "version": 1, "breakpoints": [{ "id": "mobile", "width": 375, "height": 812 }] }"#,
    )
    .expect("config");
    dir
}

/// The hash of the project's protected parts, which a trust decision is made for.
fn trust_hash(root: &std::path::Path) -> String {
    rb_config::trust::trust_state(root, &rb_config::trust::TrustStore::default())
        .expect("a state")
        .hash
}

#[test]
fn the_default_folder_is_made_and_changes_no_trust_decision() {
    let project = project();
    let root = project.path();
    let before = trust_hash(root);
    let folder = folder_to_open(root, DEFAULT_DIR).expect("made");
    assert_eq!(folder, root.join(DEFAULT_DIR));
    assert!(folder.is_dir());
    assert_eq!(
        trust_hash(root),
        before,
        "an empty .rbrowser/scripts hashes as none"
    );
    assert_eq!(
        folder_to_open(root, DEFAULT_DIR),
        Ok(folder),
        "there already"
    );
}

#[test]
fn a_missing_folder_inside_it_is_not_made_and_one_there_opens() {
    let project = project();
    let root = project.path();
    let team = ".rbrowser/scripts/team";
    let before = trust_hash(root);
    folder_to_open(root, team).expect_err("a new folder there would change the trust hash");
    assert!(!root.join(team).exists());
    assert_eq!(trust_hash(root), before);

    std::fs::create_dir_all(root.join(team)).expect("made by a person");
    assert_eq!(folder_to_open(root, team), Ok(root.join(team)));
    folder_to_open(root, "elsewhere").expect_err("outside .rbrowser/scripts");
}
