use rb_plugin_api::FailureKind;

use super::{MAX_HOPS, fetch, other_page};
use crate::fake::{FakeHost, PAGE};
use crate::key;
use crate::source::MAX_SOURCE_BYTES;

const ASKED: &str = "http://localhost:5173/invalid.html";
const HTML: &[(&str, &str)] = &[("content-type", "text/html; charset=utf-8")];

fn host() -> FakeHost {
    FakeHost::default()
}

#[test]
fn the_page_a_view_shows_is_no_other_page_whatever_its_fragment() {
    assert_eq!(other_page(None, Some(PAGE)), None);
    assert_eq!(other_page(Some(PAGE), Some(PAGE)), None);
    assert_eq!(
        other_page(Some(&format!("{PAGE}#top")), Some(&format!("{PAGE}#menu"))),
        None
    );
    assert_eq!(
        other_page(Some(ASKED), Some(PAGE)).as_deref(),
        Some(ASKED),
        "another page"
    );
    assert_eq!(
        other_page(Some(&format!("{ASKED}#x")), None).as_deref(),
        Some(ASKED),
        "a run without the view's page: the page asked for, without its fragment"
    );
}

#[test]
fn the_same_page_written_another_way_is_no_other_page() {
    // An empty path is `/`, scheme and host are case-blind, `.` segments resolve.
    assert_eq!(
        other_page(Some("https://example.com"), Some("https://example.com/")),
        None
    );
    assert_eq!(
        other_page(
            Some("HTTPS://Example.COM/a/./b"),
            Some("https://example.com/a/b")
        ),
        None
    );
    assert!(other_page(Some("https://example.com/a"), Some("https://example.com/b")).is_some());
    assert!(
        other_page(
            Some("https://example.com/?q=1"),
            Some("https://example.com/?q=2")
        )
        .is_some(),
        "another query is another page"
    );
}

#[test]
fn the_page_asked_for_is_fetched_as_the_server_sends_it() {
    let mut host = host().page(ASKED, 200, HTML, "<!DOCTYPE html><p>B</p>");
    let served = fetch(&mut host, ASKED).expect("served");
    assert_eq!(served.url, ASKED);
    assert_eq!(served.text, "<!DOCTYPE html><p>B</p>");
    assert_eq!(host.fetched.len(), 1);
    assert_eq!(host.fetched[0].method, "GET");
    assert!(
        host.fetched[0]
            .headers
            .iter()
            .all(|(name, _)| name != "authorization"),
        "the host signs in, never the plugin"
    );
}

#[test]
fn a_redirect_is_followed_and_the_findings_keep_the_address_asked_for() {
    let mut host = host()
        .page(ASKED, 302, &[("location", "/pages/invalid.html")], "")
        .page(
            "http://localhost:5173/pages/invalid.html",
            200,
            HTML,
            "<p>moved</p>",
        );
    let served = fetch(&mut host, ASKED).expect("served");
    assert_eq!(served.text, "<p>moved</p>");
    assert_eq!(served.url, ASKED);
    assert_eq!(host.fetched.len(), 2);
}

fn skipped(host: &mut FakeHost, url: &str, code: &str) -> rb_plugin_api::Failure {
    let failure = fetch(host, url).expect_err("not checked");
    assert!(failure.skips_url(), "a skip, not a failure: {failure:?}");
    assert_eq!(
        failure.code(),
        Some(key(&format!("errors.{code}")).as_str())
    );
    if !url.contains('@') {
        assert_eq!(failure.param("url"), Some(url));
    }
    failure
}

#[test]
fn without_the_http_capability_the_page_is_skipped_with_the_reason() {
    let failure = skipped(&mut host(), ASKED, "url_unfetched");
    assert_eq!(
        failure.param("reason"),
        Some("plugins.error.capability_denied")
    );
}

#[test]
fn a_refused_address_is_skipped_with_the_hosts_reason() {
    let mut host = host();
    host.pages.insert(
        ASKED.to_owned(),
        Err(rb_plugin_api::Failure::coded(
            FailureKind::AccessDenied,
            rb_plugin_api::codes::HTTP_URL_DENIED,
        )
        .with_param("url", ASKED)
        .with_param("reason", "address")),
    );
    let failure = skipped(&mut host, ASKED, "url_unfetched");
    assert_eq!(failure.param("reason"), Some("address"));
}

#[test]
fn a_page_that_asks_for_a_sign_in_is_skipped_never_validated() {
    let mut host = host().page(
        ASKED,
        401,
        &[("www-authenticate", "Basic realm=\"stage\"")],
        "<p>Sign in</p>",
    );
    let failure = skipped(&mut host, ASKED, "url_sign_in");
    assert_eq!(failure.param("status"), Some("401"));
}

#[test]
fn an_error_status_or_another_type_is_not_the_page() {
    let mut host = host().page(ASKED, 404, HTML, "<p>Not found</p>");
    let failure = skipped(&mut host, ASKED, "url_status");
    assert_eq!(failure.param("status"), Some("404"));
    let mut host = FakeHost::default().page(ASKED, 200, &[("content-type", "image/png")], "png");
    let failure = skipped(&mut host, ASKED, "url_not_html");
    assert_eq!(failure.param("type"), Some("image/png"));
}

#[test]
fn a_page_beyond_the_limit_is_skipped() {
    let large = "a".repeat(MAX_SOURCE_BYTES + 1);
    let mut host = host().page(ASKED, 200, HTML, &large);
    skipped(&mut host, ASKED, "url_too_large");
}

#[test]
fn a_redirect_loop_or_into_this_machine_from_a_public_site_is_not_followed() {
    let mut host = host().page(ASKED, 302, &[("location", ASKED)], "");
    skipped(&mut host, ASKED, "url_unfetched");
    let public = "https://example.com/";
    let mut host = FakeHost::default().page(public, 301, &[("location", "http://127.0.0.1/")], "");
    skipped(&mut host, public, "url_unfetched");
    assert_eq!(host.fetched.len(), 1, "the local address is never asked");
    let mut host = FakeHost::default();
    for hop in 0..=MAX_HOPS {
        host = host.page(
            &format!("https://example.com/{hop}"),
            302,
            &[("location", &format!("/{}", hop + 1))],
            "",
        );
    }
    skipped(&mut host, "https://example.com/0", "url_unfetched");
}

#[test]
fn an_address_that_is_no_page_to_fetch_is_skipped_unasked() {
    let mut host = host();
    let failure = skipped(&mut host, "http://user:secret@localhost/", "url_unfetched");
    assert!(host.fetched.is_empty());
    // A password in the address never reaches a log or an MCP answer.
    assert_eq!(failure.param("url"), Some("http://localhost/"));
    assert!(!format!("{failure:?}").contains("secret"));
}
