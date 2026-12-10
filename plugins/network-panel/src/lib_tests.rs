use serde_json::json;

use super::*;
use crate::fake_host::FakeHost;
use rb_plugin_api::codes;

#[test]
fn the_rules_request_answers_the_document() {
    let mut host = FakeHost::default();
    host.set("block", r#"["*/tracking.js"]"#);
    let answer = NetworkPanel
        .call_tool(
            &mut host,
            RULES_TOOL,
            r#"{"$network":{"session":"s","trusted":false}}"#,
        )
        .expect("answers");
    let answer: Value = serde_json::from_str(&answer).expect("JSON");
    assert_eq!(answer["rules"][0]["id"], "settings:block-0");
    assert_eq!(answer["cacheDisabled"], false);
}

#[test]
fn every_manifest_tool_and_command_is_served() {
    let manifest = include_str!("../manifest.toml");
    let mut host = FakeHost::default();
    for line in manifest.lines() {
        if let Some(name) = line
            .strip_prefix("name = \"")
            .and_then(|rest| rest.strip_suffix('"'))
            && name != "Network"
        {
            let result = NetworkPanel.call_tool(&mut host, name, "{}");
            assert!(
                result.as_ref().err().and_then(|f| f.code.as_deref())
                    != Some(codes::UNKNOWN_CONTRIBUTION),
                "tool {name}"
            );
        }
        if let Some(id) = line
            .strip_prefix("id = \"")
            .and_then(|rest| rest.strip_suffix('"'))
            && id != PLUGIN_ID
            && id != PANEL_ID
        {
            let result = NetworkPanel.run_command(&mut host, id, "{}");
            assert!(
                result.as_ref().err().and_then(|f| f.code.as_deref())
                    != Some(codes::UNKNOWN_CONTRIBUTION),
                "command {id}"
            );
        }
    }
    let unknown = NetworkPanel
        .call_tool(&mut host, "nope", "{}")
        .expect_err("unknown");
    assert_eq!(unknown.code.as_deref(), Some(codes::UNKNOWN_CONTRIBUTION));
}

#[test]
fn the_panel_command_asks_for_the_panel() {
    let mut host = FakeHost::default();
    let answer = NetworkPanel
        .run_command(&mut host, "panel", "")
        .expect("answers");
    assert_eq!(
        serde_json::from_str::<Value>(&answer).expect("JSON"),
        json!({ "$open": { "panel": "network" } })
    );
}

#[test]
fn arguments_that_are_no_object_are_refused() {
    let mut host = FakeHost::default();
    let refused = NetworkPanel
        .call_tool(&mut host, "list", "[1]")
        .expect_err("no object");
    assert_eq!(
        refused.code.as_deref(),
        Some("plugin.network-panel.errors.bad_args")
    );
}

/// View 1 calls the cart twice: one `endpoint.duplicate` finding on its own page.
fn asking(asked: &str) -> CheckContext {
    let cart = |id: &str| {
        json!({ "id": id, "url": "https://a.test/api/cart", "method": "GET",
                "resourceType": "Fetch", "status": 200, "mimeType": "application/json",
                "size": 300.0, "time": 1.0, "durationMs": 100.0 })
    };
    let capture = json!({ "$console": { "views": [
        { "view": 1, "network": [cart("1.1"), cart("1.2")] },
    ] } });
    CheckContext {
        view: Some(1),
        url: Some(asked.to_owned()),
        rules: vec!["endpoint.duplicate".to_owned()],
        args: CheckContext::args_asking(&capture.to_string(), Some(asked), Some("https://a.test/")),
    }
}

#[test]
fn the_check_skips_another_page_asked_for() {
    let mut host = FakeHost::with_views(vec![crate::fake_host::view(1, "Mobile", 390)]);
    let skip = NetworkPanel
        .run(&mut host, &asking("https://a.test/b"))
        .expect_err("another page");
    assert!(skip.skips_url(), "the runner shows it skipped");
    assert_eq!(skip.code(), Some(codes::URL_VIEW_ONLY));
    assert!(host.cdp_calls.is_empty(), "no view was asked");
}

#[test]
fn the_check_reads_the_views_own_page_asked_for() {
    let mut host = FakeHost::with_views(vec![crate::fake_host::view(1, "Mobile", 390)]);
    let found = NetworkPanel
        .run(&mut host, &asking("https://a.test/#top"))
        .expect("runs");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].view, Some(1));
}
