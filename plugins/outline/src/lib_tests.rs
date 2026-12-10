use rb_plugin_api::check::Check;
use rb_plugin_api::feature::Feature;
use serde_json::{Value, json};

use super::*;
use crate::fake::FakeHost;
use rb_plugin_api::codes;

#[test]
fn the_panel_command_asks_the_host_to_open_the_panel() {
    let mut host = FakeHost::default();
    let answer = Outline
        .run_command(&mut host, "panel", "{}")
        .expect("answer");
    let value: Value = serde_json::from_str(&answer).expect("json");
    assert_eq!(value, json!({ "$open": { "panel": "outline" } }));
}

#[test]
fn unknown_commands_and_tools_are_refused() {
    let mut host = FakeHost::default();
    for failure in [
        Outline
            .run_command(&mut host, "nope", "{}")
            .expect_err("command"),
        Outline
            .call_tool(&mut host, "nope", "{}")
            .expect_err("tool"),
        Outline
            .call_tool(&mut host, "@page", "{}")
            .expect_err("no page script"),
    ] {
        assert_eq!(failure.code(), Some(codes::UNKNOWN_CONTRIBUTION));
    }
}

#[test]
fn the_tools_answer_json() {
    let mut host = FakeHost::default();
    host.view(1, "Desktop", "https://site.test/")
        .page(1, &json!({ "url": "https://site.test/" }));
    let answer = Outline
        .call_tool(&mut host, "get", r#"{"sections":["headings"]}"#)
        .expect("answer");
    let value: Value = serde_json::from_str(&answer).expect("json");
    assert!(value["sections"]["headings"]["rows"].is_array());
}

#[test]
fn describe_lists_the_rules() {
    assert_eq!(Outline.describe().len(), rules::RULES.len());
}

#[test]
fn the_breakpoint_commands_and_tools_are_served() {
    let mut host = FakeHost::default();
    host.view(1, "Desktop", "https://site.test/")
        .page(1, &json!({ "url": "https://site.test/" }));
    for command in ["breakpoint_diff", "reading_order"] {
        let answer = Outline
            .run_command(&mut host, command, "{}")
            .expect("command");
        let value: Value = serde_json::from_str(&answer).expect("json");
        assert_eq!(value["$open"], json!({ "panel": "outline" }));
        let answer = Outline.call_tool(&mut host, command, "{}").expect("tool");
        let value: Value = serde_json::from_str(&answer).expect("json");
        assert!(value["findings"].is_array());
    }
}

const PAGE_A: &str = "https://site.test/a";

fn shown_host() -> FakeHost {
    let mut host = FakeHost::default();
    host.view(1, "Desktop", PAGE_A)
        .page(1, &json!({ "url": PAGE_A }));
    host
}

fn asking(asked: Option<&str>) -> CheckContext {
    CheckContext {
        view: Some(1),
        url: asked.or(Some(PAGE_A)).map(str::to_owned),
        rules: Vec::new(),
        args: CheckContext::args_asking("{}", asked, Some(PAGE_A)),
    }
}

#[test]
fn a_check_run_asking_for_another_page_is_skipped_before_the_view_is_read() {
    let mut host = shown_host();
    let skip = Outline
        .run(&mut host, &asking(Some("https://site.test/b")))
        .expect_err("another page");
    assert!(skip.skips_url(), "the runner shows it skipped, not failed");
    assert_eq!(skip.code(), Some(codes::URL_VIEW_ONLY));
    assert!(host.evaluated.is_empty(), "the view's page is never read");
}

#[test]
fn a_check_run_asking_for_the_views_own_page_checks_it() {
    let mut host = shown_host();
    Outline
        .run(&mut host, &asking(Some("https://site.test/a#main")))
        .expect("the same page");
    assert!(!host.evaluated.is_empty(), "the view's page is read");
}
