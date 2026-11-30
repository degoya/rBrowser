use rb_plugin_api::test_support::MemoryHost;

use crate::testing::{check, rendered, serve, short};

const URL: &str = "https://staging.example.test/";

/// The 401 page an auth layer answers with, its challenge when `challenge` names one.
fn behind_sign_in(challenge: Option<&str>) -> MemoryHost {
    let html = "<html><head><title>401</title></head><body><h2>Unauthorized</h2></body></html>";
    let mut host = serve(URL, html, &[]);
    let answer = host.responses.get_mut(URL).expect("served");
    answer.status = 401;
    if let Some(challenge) = challenge {
        answer
            .headers
            .push(("WWW-Authenticate".to_owned(), challenge.to_owned()));
    }
    host
}

/// RB-099-30: an answer that asks for a sign-in is said as such, and the sign-in page's own HTML
/// is judged by no rule.
#[test]
fn a_page_that_asks_for_a_sign_in_is_reported_as_such() {
    let mut host = behind_sign_in(Some("Basic realm=\"Staging\""));
    let findings = check(&mut host, URL, None);
    assert_eq!(short(&findings, ""), ["index.status index.sign_in"]);
    assert!(
        findings[0]
            .params
            .contains(&("status".to_owned(), "401".to_owned()))
    );
}

#[test]
fn a_401_without_a_challenge_is_the_pages_own_status() {
    let mut host = behind_sign_in(None);
    let findings = check(&mut host, URL, None);
    assert!(
        short(&findings, "index").contains(&"index.status index.status".to_owned()),
        "{findings:?}"
    );
}

/// RB-099-30, review: with a view showing the real page, the rules of the rendered page run, but
/// none reads the sign-in answer's headers or HTML (head, meta charset, canonical `Link`).
#[test]
fn no_rule_reads_the_sign_in_answer_beside_a_rendered_page() {
    let mut host = behind_sign_in(Some("Basic realm=\"Staging\""));
    if let Some(answer) = host.responses.get_mut(URL) {
        answer.headers.push((
            "Link".to_owned(),
            "<https://elsewhere.test/>; rel=\"canonical\"".to_owned(),
        ));
    }
    let page = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
        <meta name=\"viewport\" content=\"width=device-width\"><title>Shop</title></head>\
        <body><h1>Shop</h1></body></html>";
    let view = rendered(URL, page);
    let findings = check(&mut host, URL, Some(&view));
    assert!(short(&findings, "head.").is_empty(), "{findings:?}");
    assert!(short(&findings, "meta.charset").is_empty(), "{findings:?}");
    // The sign-in's `Link` canonical is not the page's: at most the rendered page's own
    // `canonical.missing`.
    assert!(
        short(&findings, "canonical.")
            .iter()
            .all(|finding| finding.starts_with("canonical.missing")),
        "{findings:?}"
    );
    assert_eq!(short(&findings, "index"), ["index.status index.sign_in"]);
}
