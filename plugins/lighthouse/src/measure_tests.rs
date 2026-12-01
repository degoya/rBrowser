use rb_plugin_api::FailureKind;

use super::*;
use crate::fake::fixture;

fn report(code: Option<&str>, message: Option<&str>) -> lhr::Report {
    let mut report = lhr::parse(&fixture("lhr-mobile.json")).expect("the fixture reads");
    report.runtime_error = code.map(str::to_owned);
    report.runtime_message = message.map(str::to_owned);
    report
}

#[test]
fn a_measured_page_is_no_failure() {
    assert!(runtime_failure(&report(None, None)).is_none());
}

#[test]
fn a_page_that_did_not_load_names_the_code_and_the_reason() {
    let refused = report(
        Some("FAILED_DOCUMENT_REQUEST"),
        Some(
            "Lighthouse was unable to reliably load the page. (Details: net::ERR_CONNECTION_REFUSED)",
        ),
    );
    let failure = runtime_failure(&refused).expect("a failure");
    assert_eq!(failure.kind, FailureKind::Other);
    assert_eq!(
        failure.code(),
        Some("plugin.lighthouse.errors.page_not_loaded")
    );
    assert_eq!(failure.param("code"), Some("FAILED_DOCUMENT_REQUEST"));
    assert_eq!(failure.param("reason"), Some("net::ERR_CONNECTION_REFUSED"));

    let server = report(
        Some("ERRORED_DOCUMENT_REQUEST"),
        Some("Lighthouse was unable to reliably load the page. (Status code: 500)"),
    );
    let failure = runtime_failure(&server).expect("a failure");
    assert_eq!(failure.param("reason"), Some("HTTP 500"));

    let other = report(Some("NO_FCP"), Some("The page did not paint any content."));
    let failure = runtime_failure(&other).expect("a failure");
    assert_eq!(
        failure.param("reason"),
        Some("The page did not paint any content.")
    );

    let bare = report(Some("NO_FCP"), None);
    let failure = runtime_failure(&bare).expect("a failure");
    assert_eq!(failure.param("reason"), Some("NO_FCP"));
}

#[test]
fn a_page_that_asks_for_a_sign_in_says_so() {
    for message in [
        "Lighthouse was unable to reliably load the page. (Details: net::ERR_INVALID_AUTH_CREDENTIALS)",
        "Lighthouse was unable to reliably load the page. (Status code: 401)",
    ] {
        let failure = runtime_failure(&report(Some("ERRORED_DOCUMENT_REQUEST"), Some(message)))
            .expect("a failure");
        assert_eq!(failure.kind, FailureKind::AccessDenied, "{message}");
        assert_eq!(
            failure.code(),
            Some("plugin.lighthouse.errors.sign_in_required"),
            "{message}"
        );
        assert_eq!(failure.param("code"), Some("ERRORED_DOCUMENT_REQUEST"));
    }
    let forbidden = report(
        Some("ERRORED_DOCUMENT_REQUEST"),
        Some("Lighthouse was unable to reliably load the page. (Status code: 403)"),
    );
    assert_eq!(
        runtime_failure(&forbidden).and_then(|f| f.code().map(str::to_owned)),
        Some("plugin.lighthouse.errors.page_not_loaded".to_owned())
    );
}
