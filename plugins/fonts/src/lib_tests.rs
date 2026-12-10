use rb_plugin_api::check::Check;
use rb_plugin_api::feature::Feature;

use super::*;
use crate::fake::FakeHost;
use rb_plugin_api::codes;

#[test]
fn the_panel_command_opens_the_panel() {
    let mut host = FakeHost::default();
    let answer = Fonts.run_command(&mut host, "panel", "{}").expect("panel");
    assert_eq!(answer, r#"{"$open":{"panel":"fonts"}}"#);
}

#[test]
fn unknown_commands_and_tools_are_refused() {
    let mut host = FakeHost::default();
    for failure in [
        Fonts
            .run_command(&mut host, "nope", "")
            .expect_err("command"),
        Fonts.call_tool(&mut host, "nope", "").expect_err("tool"),
    ] {
        assert_eq!(failure.code(), Some(codes::UNKNOWN_CONTRIBUTION));
    }
    let failure = Fonts
        .call_tool(&mut host, "list", "[1]")
        .expect_err("arguments");
    assert_eq!(failure.code(), Some(codes::INVALID));
}

#[test]
fn describe_names_every_rule_with_its_title_key() {
    let rules = Fonts.describe();
    assert_eq!(rules.len(), rules::RULES.len());
    assert!(
        rules
            .iter()
            .all(|rule| rule.title == key(&format!("rules.{}", rule.id)))
    );
    assert!(rules.iter().all(|rule| rule.id.len() <= 64));
}

const PAGE_A: &str = "http://localhost:8080/fonts/index.html";

fn shown_host() -> FakeHost {
    let mut host = FakeHost::default();
    host.view(1, "Desktop", 1280, PAGE_A);
    host.pages
        .insert(1, include_str!("../tests/fixtures/wide.json").to_owned());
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
    let skip = Fonts
        .run(
            &mut host,
            &asking(Some("http://localhost:8080/fonts/b.html")),
        )
        .expect_err("another page");
    assert!(skip.skips_url(), "the runner shows it skipped, not failed");
    assert_eq!(skip.code(), Some(codes::URL_VIEW_ONLY));
    assert!(host.evaluated.is_empty(), "the view's page is never read");
}

#[test]
fn a_check_run_asking_for_the_views_own_page_checks_it() {
    let own = Fonts
        .run(&mut shown_host(), &asking(None))
        .expect("the view's page");
    let asked = Fonts
        .run(
            &mut shown_host(),
            &asking(Some("http://localhost:8080/fonts/index.html#top")),
        )
        .expect("the same page");
    assert_eq!(asked.len(), own.len());
}
