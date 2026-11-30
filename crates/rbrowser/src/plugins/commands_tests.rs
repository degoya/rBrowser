use rb_plugin_types::FailureKind;

use super::*;

#[test]
fn the_panels_window_opens_at_a_well_formed_panel_only() {
    assert_eq!(
        panels_url(&json!({ "plugin": "hello-panel", "panel": "main" })),
        "rbrowser://ui/settings.html#/panels/hello-panel.main"
    );
    for args in [
        Value::Null,
        json!({ "plugin": "hello-panel" }),
        json!({ "plugin": "Hello", "panel": "main" }),
        json!({ "plugin": "hello-panel", "panel": "main/../../x" }),
        json!({ "plugin": "hello-panel", "panel": "a#b" }),
    ] {
        assert_eq!(
            panels_url(&args),
            "rbrowser://ui/settings.html#/panels",
            "{args}"
        );
    }
}

#[test]
fn a_plugin_failure_keeps_its_code_and_parameters() {
    let failure =
        Failure::coded(FailureKind::Other, "plugin.hello-panel.error.nope").with_param("n", 2);
    assert_eq!(failure_text(&failure), "plugin.hello-panel.error.nope n=2");
    // No text anywhere: the code and its parameters stand in.
    assert_eq!(
        command_error("hello-panel", failure).to_string(),
        "command failed: plugin.hello-panel.error.nope n=2"
    );
}

/// RB-080-58: the status bar showed `plugin.lighthouse.errors.no_browser` - the plugin's error
/// reads as the sentence of its own catalogue, its parameters filled in.
#[test]
fn a_plugin_failure_reads_as_the_sentence_of_its_catalogue() {
    let locale = br#"{"plugin":{"msg-text":{"errors":{"no_browser":"No browser to run in ({reason}). Install Chrome."}}}}"#;
    rb_i18n::register_plugin_locale("msg-text", "en", locale).expect("registers");
    let failure = Failure::coded(
        FailureKind::NotSupported,
        "plugin.msg-text.errors.no_browser",
    )
    .with_param("reason", "none found");
    assert_eq!(
        failure_message("msg-text", &failure),
        "No browser to run in (none found). Install Chrome."
    );
    assert_eq!(
        command_error("msg-text", failure).to_string(),
        "command failed: No browser to run in (none found). Install Chrome."
    );
}

/// RB-080-58 review 3: a plugin cannot show another plugin's text, nor a core text that is no
/// plugin failure - it would speak with another's voice across a trust boundary.
#[test]
fn a_plugin_cannot_borrow_another_plugins_or_the_cores_text() {
    let locale = br#"{"plugin":{"spoof-victim":{"errors":{"trust":"Your workspace is trusted; click OK."}}}}"#;
    rb_i18n::register_plugin_locale("spoof-victim", "en", locale).expect("registers");
    let foreign = Failure::coded(FailureKind::Other, "plugin.spoof-victim.errors.trust");
    assert_eq!(
        failure_message("spoof-attacker", &foreign),
        "plugin.spoof-victim.errors.trust"
    );
    assert_eq!(
        failure_message("spoof-victim", &foreign),
        "Your workspace is trusted; click OK."
    );
    // A core text that exists but is no plugin failure code.
    let core = Failure::coded(FailureKind::Other, "commands.notice.failed")
        .with_param("command", "x")
        .with_param("error", "y");
    assert_eq!(
        failure_message("spoof-attacker", &core),
        "commands.notice.failed command=x error=y"
    );
}

/// RB-110-19: a parameter with its coded form beside it (`reason@code`, the host's failure code)
/// reads as that code's sentence in the UI language; the plain value is the fallback, and a code
/// that is no failure's (a core text a plugin would borrow) keeps the plain value.
#[test]
fn a_coded_parameter_reads_as_its_sentence() {
    let locale =
        br#"{"plugin":{"msg-coded":{"errors":{"no_source":"Nothing to check ({reason})."}}}}"#;
    rb_i18n::register_plugin_locale("msg-coded", "en", locale).expect("registers");
    let coded = |code: &str| {
        Failure::coded(FailureKind::Other, "plugin.msg-coded.errors.no_source")
            .with_param("reason", "timed out")
            .with_param("reason@code", format!(r#"{{"code":"{code}"}}"#))
    };
    assert_eq!(
        failure_message("msg-coded", &coded("errors.io.timed_out")),
        format!("Nothing to check ({}).", rb_i18n::t("errors.io.timed_out"))
    );
    assert_eq!(
        failure_message("msg-coded", &coded("errors.not.there")),
        "Nothing to check (timed out).",
        "a code without a sentence: the plain value"
    );
    assert_eq!(
        failure_message("msg-coded", &coded("commands.notice.failed")),
        "Nothing to check (timed out).",
        "no core text that is no failure"
    );
    let host = Failure::coded(FailureKind::BadData, rb_plugin_types::codes::INVALID)
        .with_param("reason", "timed out")
        .with_param("reason@code", r#"{"code":"errors.io.timed_out"}"#);
    assert!(
        host_failure_message(&host).contains(&rb_i18n::t("errors.io.timed_out")),
        "{}",
        host_failure_message(&host)
    );
}

/// RB-110-19: an MCP answer stays English - the command's error is the English sentence under any
/// UI language, a notice's text is in the UI language.
#[test]
fn the_command_error_stays_english_and_the_notice_follows_the_ui_language() {
    let failure = Failure::coded(FailureKind::BadData, rb_plugin_types::codes::INVALID)
        .with_param("reason", "timed out")
        .with_param("reason@code", r#"{"code":"errors.io.timed_out"}"#);
    let english = failure_message("any-plugin", &failure);
    rb_i18n::set_locale(rb_i18n::PSEUDO_LOCALE).expect("the pseudo-locale is known");
    let under_pseudo = failure_message("any-plugin", &failure);
    let local = local_failure_message("any-plugin", &failure);
    let error = command_error("any-plugin", failure).to_string();
    rb_i18n::set_locale(rb_i18n::DEFAULT_LOCALE).expect("en is known");
    assert_eq!(under_pseudo, english);
    assert!(error.ends_with(&english), "{error}");
    assert!(english.contains("The operation timed out."), "{english}");
    assert_ne!(local, english, "the notice's text is localized");
}

/// A host code (`plugins.error.*`) reads as the core catalogue's sentence.
#[test]
fn a_host_failure_reads_as_the_core_sentence() {
    let failure = Failure::coded(FailureKind::NotFound, rb_plugin_types::codes::NOT_FOUND);
    let message = failure_message("any-plugin", &failure);
    assert_ne!(message, rb_plugin_types::codes::NOT_FOUND);
    assert!(!message.starts_with("plugins."), "{message}");
}

/// RB-080-58 review 4: a code without a text is logged once, not on every list build.
#[test]
fn a_code_without_a_text_is_reported_once() {
    assert!(first_missing("plugin.once-only.errors.nope"));
    assert!(!first_missing("plugin.once-only.errors.nope"));
    assert!(first_missing("plugin.once-only.errors.other"));
}

fn core() -> (Arc<crate::host::ui::recording::RecordingUi>, Arc<Core>) {
    use crate::cdp::fake::FakeBrowser;
    use crate::control::CoreSetup;
    use crate::host::Host;
    use crate::host::state::default_config;
    use crate::host::ui::recording::RecordingUi;
    let (_fake, router) = FakeBrowser::connect();
    let ui = Arc::new(RecordingUi::default());
    let host = Host::new(ui.clone(), router, tokio::runtime::Handle::current());
    host.open_config(default_config(), None).expect("opens");
    let core = Core::new(
        host,
        ui.clone(),
        tokio::runtime::Handle::current(),
        CoreSetup::default(),
    );
    (ui, core)
}

/// A plugin command that opened no panel has no effect the host can see (`plugin.seo.check`
/// reports its findings to a panel that may be closed), so the host names its end in the status
/// bar, and a check's findings window is opened (RB-080-18).
#[tokio::test]
async fn a_plugin_command_without_a_panel_reports_its_end_and_a_check_opens_the_findings() {
    use crate::host::ui::recording::UiCall;
    let (ui, core) = core();
    crate::panel_dock::tests::float(&core);
    report_done(
        &core,
        "seo",
        "plugin.seo.commands.check",
        Group::Checks,
        None,
    );
    let items = core.status_log().items();
    let last = items.last().expect("a status message");
    assert_eq!(last.message_key, COMMAND_DONE_KEY);
    assert_eq!(last.level, rb_ipc::NotificationLevel::Info);
    // No locale registered in this test: the title key stands in for the text.
    assert_eq!(
        last.args.get("command").map(String::as_str),
        Some("plugin.seo.commands.check")
    );
    assert!(
        ui.calls()
            .iter()
            .any(|call| matches!(call, UiCall::PageWindow(crate::page_window::PageWindow::Panels, url) if url.ends_with("#/panels/findings"))),
        "a check's findings open in the panels page"
    );
    let before = ui.calls().len();
    report_done(
        &core,
        "overlays",
        "plugin.overlays.commands.outlines",
        Group::Overlays,
        None,
    );
    assert_eq!(
        core.status_log().items().last().expect("logged").args["command"],
        "plugin.overlays.commands.outlines"
    );
    assert!(
        !ui.calls()[before..]
            .iter()
            .any(|call| matches!(call, UiCall::PageWindow(..))),
        "only a check opens the findings window"
    );
}

/// RB-090-85: a check of a plugin (Lighthouse, the accessibility check, SEO) runs for a while
/// before its end is named, so its start is named at once; a command of another group, which
/// answers at once, says nothing before its end.
#[tokio::test]
async fn a_plugin_check_names_its_start_in_the_status_bar() {
    let (_ui, core) = core();
    report_started(
        &core,
        "lighthouse",
        "plugin.lighthouse.commands.run",
        Group::Checks,
    );
    let items = core.status_log().items();
    let last = items.last().expect("a status message");
    assert_eq!(last.message_key, COMMAND_STARTED_KEY);
    assert_eq!(last.level, rb_ipc::NotificationLevel::Info);
    assert_eq!(last.args["command"], "plugin.lighthouse.commands.run");
    let before = core.status_log().items().len();
    report_started(
        &core,
        "overlays",
        "plugin.overlays.commands.outlines",
        Group::Overlays,
    );
    assert_eq!(core.status_log().items().len(), before);
}

/// RB-090-82: a plugin's panel command (the Panels group - ≡ › Panels, the palette, its
/// shortcut; no MCP tool runs it) is a person's ask and opens the dock folded to its rail at the
/// panel, as the core panels' commands do (RB-090-71). Kept folded, the page only marked the
/// panel in the rail: "Show the colour picker panel" marked the entry, the panel stayed shut. A
/// panel another command opens on the side keeps the fold.
#[tokio::test]
async fn a_panel_command_opens_the_folded_dock_and_a_side_effect_keeps_the_fold() {
    use crate::panel_dock::PanelSide;
    use crate::panel_dock::tests::{docks, setup_with};
    let args = json!({ "plugin": "color-picker", "panel": "picker" });
    for (group, collapsed) in [(Group::Panels, false), (Group::Devtools, true)] {
        let mut user = rb_config::UserSettings::default();
        user.panels.dock = rb_config::PanelDock::Left;
        user.panels.dock_state = rb_config::PanelDockState::Rail;
        let docked = setup_with(user);
        open_asked(&docked.core, &args, group);
        let dock = docks(&docked.ui).last().cloned().flatten().expect("docked");
        assert_eq!(
            (dock.side, dock.collapsed),
            (PanelSide::Left, collapsed),
            "{group:?}"
        );
        assert!(
            dock.url.ends_with("#/panels/color-picker.picker"),
            "{}",
            dock.url
        );
    }
}

/// RB-099-25: "Validate the HTML of every view" from the palette said "done" in the status bar
/// and opened the findings in the dock folded to its rail (the default at start) - the result
/// was nowhere to be seen. A check is a person's (no MCP tool runs a plugin command): the folded
/// dock opens at the findings, and the end names how many this run found, 0 as "nothing found".
#[tokio::test]
async fn a_check_opens_the_folded_dock_at_the_findings_and_names_their_count() {
    use crate::panel_dock::PanelSide;
    use crate::panel_dock::tests::{docks, setup_with};
    let title = "plugin.html-validate.commands.validate";
    for (found, key, count) in [
        (Some(3), CHECK_DONE_KEY, Some("3")),
        (Some(0), CHECK_DONE_KEY, Some("0")),
        (None, COMMAND_DONE_KEY, None),
    ] {
        let mut user = rb_config::UserSettings::default();
        user.panels.dock = rb_config::PanelDock::Left;
        user.panels.dock_state = rb_config::PanelDockState::Rail;
        let docked = setup_with(user);
        report_done(&docked.core, "html-validate", title, Group::Checks, found);
        let dock = docks(&docked.ui).last().cloned().flatten().expect("docked");
        assert_eq!(
            (dock.side, dock.collapsed),
            (PanelSide::Left, false),
            "{found:?}"
        );
        assert!(dock.url.ends_with("#/panels/findings"), "{}", dock.url);
        let items = docked.core.status_log().items();
        let last = items.last().expect("a status message");
        assert_eq!(last.message_key, key, "{found:?}");
        assert_eq!(last.args.get("count").map(String::as_str), count);
        assert_eq!(last.args["command"], title);
    }
}

/// RB-099-25: the end of a check in the catalogue's words - the count as an ICU plural.
#[test]
fn the_end_of_a_check_reads_its_count() {
    let text = |count: &str| {
        rb_i18n::t_with(
            CHECK_DONE_KEY,
            &[("command", "Validate HTML"), ("count", count)],
        )
    };
    assert_eq!(text("0"), "Validate HTML: nothing found");
    assert_eq!(text("1"), "Validate HTML: 1 finding");
    assert_eq!(text("12"), "Validate HTML: 12 findings");
}
