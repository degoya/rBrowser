use std::sync::Arc;

use rb_commands::{CommandError, McpCoverage};
use rb_ipc::{CommandInfo, CoreToShell};
use rb_mcp::{Backend as _, LogStore};
use serde_json::Value;

use super::{PERSON_ONLY, REFUSED, check, runnable};
use crate::control::Core;
use crate::mcp::backend::CoreBackend;
use crate::mcp::tests::core;

/// Every command of the registry, as the window registers them.
fn commands(core: &Core) -> Vec<CommandInfo> {
    let CoreToShell::Commands { commands, .. } = core.commands() else {
        panic!("the commands answer");
    };
    assert!(commands.len() > 40, "{}", commands.len());
    commands
}

/// Whether the registry keeps `info` from MCP: an omitted reason of a class MCP does not run, or
/// a person's command whatever its coverage.
fn kept_from_mcp(info: &CommandInfo) -> bool {
    !runnable(&info.mcp) || PERSON_ONLY.iter().any(|(id, _)| *id == info.id)
}

#[test]
fn only_a_tool_s_command_and_a_display_or_ui_one_are_runnable() {
    assert!(runnable(&McpCoverage::Covered("navigate".to_owned())));
    for reason in [
        "ui-only",
        "ui-only: grid zoom",
        "display only; status_messages reads the messages",
        "display switch; settings_set writes ui.statusBar.visible",
    ] {
        assert!(
            runnable(&McpCoverage::Omitted(reason.to_owned())),
            "{reason}"
        );
    }
    // Security first: every other reason - the three classes the coverage table names, a
    // person's decision or dialog, a download, a reason of no known kind - is a person's.
    for reason in [
        "protected: trust only via UI",
        "secrets: Basic auth credentials and login state are a person's",
        "human-only: shares the site on the internet",
        "a person's decision: it writes the project config",
        "a person's dialog: MCP can neither open nor answer the setup wizard",
        "downloads browser binaries from the network; only by the user",
        "app display setting; settings_set writes ui.theme",
        "UI-only: the class is spelled in lower case",
        "",
    ] {
        assert!(
            !runnable(&McpCoverage::Omitted(reason.to_owned())),
            "{reason}"
        );
    }
}

#[test]
fn a_refusal_names_the_command_and_the_registry_s_reason() {
    let refused = check(
        "trust.grant",
        &McpCoverage::Omitted("protected: trust only via UI".into()),
    );
    let Err(CommandError::Failed(text)) = refused else {
        panic!("refused: {refused:?}");
    };
    assert!(text.contains("trust.grant"), "{text}");
    assert!(text.contains("protected: trust only via UI"), "{text}");
    assert_eq!(
        check("view.navigate", &McpCoverage::Covered("navigate".into())),
        Ok(())
    );
    // A person's command is refused even though a tool covers it: `update_install` asks the
    // person, the command installs.
    let refused = check(
        crate::updates::INSTALL_COMMAND,
        &McpCoverage::Covered("update_install".into()),
    );
    assert!(
        matches!(&refused, Err(CommandError::Failed(text)) if text.contains("update_install")),
        "{refused:?}"
    );
}

/// RB-100-36: the one check, walked over every command the window registers - a new protected
/// command falls under it by its `omitted` reason, without another line of code. A refused
/// handler never runs, so the walk starts nothing; should the check ever let one through, the
/// assertion below fails.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_command_the_registry_keeps_from_mcp_is_refused_with_its_reason() {
    let core = core();
    let backend = CoreBackend::new(&core, Arc::new(LogStore::default()));
    let commands = commands(&core);
    let kept: Vec<&CommandInfo> = commands.iter().filter(|info| kept_from_mcp(info)).collect();
    for info in &kept {
        let refused = backend.run_command(&info.id, Value::Null);
        let Err(CommandError::Failed(text)) = &refused else {
            panic!("{} ran over MCP: {refused:?}", info.id);
        };
        // The check's refusal, not a handler's failure: the handler never ran.
        assert!(text.contains(REFUSED), "{}: {text}", info.id);
        assert!(text.contains(&info.id), "{}: {text}", info.id);
        let reason = match PERSON_ONLY.iter().find(|(id, _)| *id == info.id) {
            Some((_, reason)) => (*reason).to_owned(),
            None => match &info.mcp {
                McpCoverage::Omitted(reason) => reason.clone(),
                McpCoverage::Covered(tool) => panic!("{}: covered by {tool}", info.id),
            },
        };
        assert!(text.contains(&reason), "{}: {text}", info.id);
    }
    // What the eight hand-written refusals of `run_command` kept from MCP before (RB-090-71,
    // RB-090-14, RB-091-05, RB-100-21, RB-094-23, RB-094-08, RB-094-13) is among them.
    let kept_ids: Vec<&str> = kept.iter().map(|info| info.id.as_str()).collect();
    for id in [
        crate::portal::offer::ADD_ASSET_ORIGIN,
        crate::updates::INSTALL_COMMAND,
        crate::first_run::COMMAND,
        crate::instance::open::OPEN,
        crate::instance::open::NEW,
        crate::restart::COMMAND,
        crate::basic_auth::AUTH,
        crate::session_state::EXPORT,
        crate::session_state::IMPORT,
        "plugins.install",
        // MCP can neither grant workspace trust nor install or trust a plugin.
        "trust.grant",
        "plugins.trust_key",
    ] {
        assert!(kept_ids.contains(&id), "{id} is not refused: {kept_ids:?}");
    }
}

/// Nothing a core tool runs today is refused: every command a tool covers passes, and the one
/// `ui-only` command a tool runs (`canvas_zoom` "fit") too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_command_a_tool_runs_passes_the_check() {
    let core = core();
    let commands = commands(&core);
    for info in &commands {
        let person_only = PERSON_ONLY.iter().any(|(id, _)| *id == info.id);
        if matches!(info.mcp, McpCoverage::Covered(_)) && !person_only {
            assert_eq!(check(&info.id, &info.mcp), Ok(()), "{}", info.id);
        }
    }
    let fit = commands
        .iter()
        .find(|info| info.id == "layout.zoom_to_fit")
        .expect("layout.zoom_to_fit is registered");
    assert_eq!(check(&fit.id, &fit.mcp), Ok(()));
}

/// The list of a person's commands names registered commands only, so it cannot rot unseen.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_person_only_command_is_registered() {
    let core = core();
    let commands = commands(&core);
    for (id, reason) in PERSON_ONLY {
        assert!(
            commands.iter().any(|info| info.id == *id),
            "{id} is not registered"
        );
        assert!(!reason.is_empty(), "{id}");
    }
}

/// A retired id runs its successor, so the successor's definition is the one checked.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_retired_id_is_checked_as_its_successor() {
    let core = core();
    let mut seen = None;
    let refused = core.run_command_checked("canvas.zoom.fit", Value::Null, |def| {
        seen = Some((def.id.to_string(), def.mcp.clone()));
        Err(CommandError::Failed("stopped by the test".to_owned()))
    });
    assert!(
        matches!(refused, Err(CommandError::Failed(_))),
        "{refused:?}"
    );
    let (id, coverage) = seen.expect("the check saw a definition");
    assert_eq!(id, "layout.zoom_to_fit");
    assert_eq!(check("canvas.zoom.fit", &coverage), Ok(()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_command_stays_unknown() {
    let core = core();
    let backend = CoreBackend::new(&core, Arc::new(LogStore::default()));
    let refused = backend.run_command("no.such_command", Value::Null);
    assert!(
        matches!(refused, Err(CommandError::UnknownCommand(_))),
        "{refused:?}"
    );
}
