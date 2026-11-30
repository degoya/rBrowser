//! The runner and the page asked for: the host's skip of a check plugin that does not follow
//! `url` (RB-099-44) - a job asking for another page than its view's never reaches such a
//! plugin - and no user info in what a run keeps (RB-099-45).

use std::collections::BTreeMap;
use std::sync::Arc;

use rb_plugin_types::{CheckSkip, SKIP_URL, Severity, codes};
use serde_json::json;

use super::tests::{request, runner, views};
use super::{RunRequest, RunView};
use crate::checks::testing::{FakeSource, finding, rule};
use crate::checks::{CheckSource, JobState, RunControl, SkipReason};

/// A plugin as the SDK template builds it: no `follows_url` in its manifest.
fn template(follows_url: bool) -> Arc<FakeSource> {
    let mut source = FakeSource::new(
        "third-party",
        vec![rule("title", None)],
        vec![finding("title", Severity::Warning, "title")],
    );
    source.follows_url = follows_url;
    Arc::new(source)
}

fn asking(url: Option<&str>, views: Vec<RunView>) -> RunRequest {
    let mut asked = request(views);
    asked.url = url.map(str::to_owned);
    asked
}

/// One view on `page`.
fn on(page: &str) -> Vec<RunView> {
    vec![RunView {
        id: 1,
        breakpoint: Some("mobile".to_owned()),
        url: Some(page.to_owned()),
        page: Some(page.to_owned()),
    }]
}

#[tokio::test]
async fn a_plugin_that_does_not_follow_url_is_skipped_for_another_page_and_never_called() {
    let source = template(false);
    let outcome = runner(json!({}))
        .run_with(
            &[source.clone() as Arc<dyn CheckSource>],
            asking(Some("https://site.test/b.html"), views(&["mobile"])),
            &RunControl::default(),
        )
        .await;
    assert!(source.contexts().is_empty(), "the plugin is never called");
    assert!(outcome.file.findings.is_empty(), "no finding under page B");
    assert!(
        outcome.file.failures.is_empty(),
        "a skip, not a failure: {:?}",
        outcome.file.failures
    );
    // The same skip a first-party plugin's `views_page_only()` gives (RB-099-43).
    assert_eq!(
        outcome.jobs[0].state,
        JobState::Skipped {
            reason: SkipReason::Url,
            engine: None,
            code: Some(codes::URL_VIEW_ONLY.to_owned()),
            params: BTreeMap::from([("url".to_owned(), "https://site.test/b.html".to_owned())]),
        }
    );
    assert_eq!(
        outcome.file.skipped,
        vec![CheckSkip {
            plugin: "third-party".to_owned(),
            view: Some(1),
            reason: SKIP_URL.to_owned(),
            engine: None,
        }]
    );
}

#[tokio::test]
async fn a_plugin_that_follows_url_is_called_for_another_page() {
    let source = template(true);
    let outcome = runner(json!({}))
        .run_with(
            &[source.clone() as Arc<dyn CheckSource>],
            asking(Some("https://site.test/b.html"), views(&["mobile"])),
            &RunControl::default(),
        )
        .await;
    let contexts = source.contexts();
    assert_eq!(contexts.len(), 1);
    assert_eq!(contexts[0].url.as_deref(), Some("https://site.test/b.html"));
    assert_eq!(outcome.jobs[0].state, JobState::Done { findings: 1 });
    assert!(outcome.file.skipped.is_empty());
}

#[tokio::test]
async fn the_views_own_page_asked_for_reaches_the_plugin() {
    // A fragment or a trailing `/` names the same page.
    for (page, asked) in [
        ("https://site.test/", "https://site.test/#top"),
        ("https://site.test/", "https://site.test"),
        ("https://site.test/docs/", "https://site.test/docs"),
        ("https://site.test/docs", "https://site.test/docs/#intro"),
    ] {
        let source = template(false);
        let outcome = runner(json!({}))
            .run_with(
                &[source.clone() as Arc<dyn CheckSource>],
                asking(Some(asked), on(page)),
                &RunControl::default(),
            )
            .await;
        assert_eq!(source.contexts().len(), 1, "{page} asked as {asked}");
        assert_eq!(
            outcome.jobs[0].state,
            JobState::Done { findings: 1 },
            "{page} asked as {asked}"
        );
        assert!(outcome.file.skipped.is_empty(), "{page} asked as {asked}");
    }
}

#[tokio::test]
async fn a_run_without_url_reaches_the_plugin() {
    let source = template(false);
    let file = runner(json!({}))
        .run(
            &[source.clone() as Arc<dyn CheckSource>],
            asking(None, views(&["mobile", "desktop"])),
        )
        .await;
    assert_eq!(source.contexts().len(), 2, "every view is checked");
    assert_eq!(file.findings.len(), 1);
    assert!(file.skipped.is_empty());
}

#[tokio::test]
async fn a_page_asked_for_without_a_view_skips_a_plugin_that_does_not_follow_url() {
    // No view shows the page, so a plugin reading a view's page has none to read.
    let source = template(false);
    let outcome = runner(json!({}))
        .run_with(
            &[source.clone() as Arc<dyn CheckSource>],
            asking(Some("https://site.test/page"), Vec::new()),
            &RunControl::default(),
        )
        .await;
    assert!(source.contexts().is_empty());
    assert!(matches!(
        outcome.jobs[0].state,
        JobState::Skipped {
            reason: SkipReason::Url,
            ..
        }
    ));
    assert_eq!(outcome.file.skipped[0].view, None);
    assert!(outcome.file.failures.is_empty());
}

// RB-099-45: a page with user info is matched and stored without it - an ignore written for the
// address the person sees holds, and neither the run's file nor a failure names the password.
#[tokio::test]
async fn user_info_is_left_out_before_the_ignores_and_in_the_file_and_failures() {
    let mut own = finding("title", Severity::Warning, "title");
    own.url = Some("https://user:geheim@site.test/ignored".to_owned());
    let mut seo = FakeSource::new(
        "seo",
        vec![rule("title", None)],
        vec![own, finding("title", Severity::Warning, "h1")],
    );
    seo.follows_url = true;
    let mut broken = FakeSource::new("broken", vec![rule("x", None)], Vec::new());
    broken.follows_url = true;
    broken.fail_with = Some(
        rb_plugin_types::Failure::coded(rb_plugin_types::FailureKind::Other, codes::TIMED_OUT)
            .with_param("url", "https://user:geheim@site.test/"),
    );
    let outcome = runner(json!({ "ignore": [{ "url": "https://site.test/ignored" }] }))
        .run_with(
            &[Arc::new(seo) as Arc<dyn CheckSource>, Arc::new(broken)],
            asking(Some("https://user:geheim@site.test/"), views(&["mobile"])),
            &RunControl::default(),
        )
        .await;
    let file = &outcome.file;
    assert_eq!(file.findings.len(), 1, "the ignored one is dropped");
    assert_eq!(file.url.as_deref(), Some("https://site.test/"));
    assert_eq!(
        file.failures[0].params.get("url").map(String::as_str),
        Some("https://site.test/")
    );
    let text = serde_json::to_string(file).expect("the run serializes");
    assert!(!text.contains("geheim"), "{text}");
}
