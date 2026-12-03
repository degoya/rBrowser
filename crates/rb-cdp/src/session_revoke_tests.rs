//! RB-090-06: request interception only on a page's session (S11), and a held target that
//! turns hidden taken from the client (S12).

use serde_json::json;

use super::tests::{answer, call, with_child};
use super::*;
use crate::target_filter::HiddenTargets;

/// RB-090-06 (S11): `Fetch.enable` on the browser session is refused; on a page's session -
/// a child or a page connection's root - it is sent.
#[test]
fn request_interception_is_a_page_sessions_not_the_browser_sessions() {
    let session = with_child();
    for method in ["Fetch.enable", "Network.setRequestInterception"] {
        let refused = answer(
            &session,
            json!({"id": 1, "method": method, "params": {"patterns": [{"urlPattern": "*"}]}}),
        );
        assert_eq!(refused["error"]["code"], json!(-32000), "{method}");
    }
    let child = call(
        &session,
        json!({"id": 2, "sessionId": "C1", "method": "Fetch.enable", "params": {"patterns": [{"urlPattern": "*"}]}}),
    );
    assert_eq!(child.session, "C1");
    let page = ClientSession::page("P".to_owned(), "V1".to_owned());
    let own = call(&page, json!({"id": 3, "method": "Fetch.enable"}));
    assert_eq!(own.session, "P");
}

/// RB-090-06 (S12): a target the client holds that navigates to a hidden URL (an extension's
/// page) is taken from it - from whichever session the browser says so, the proxy's own watch
/// among them -, and the client's further messages on that session are refused.
#[test]
fn a_held_target_that_turns_hidden_is_taken_from_the_client() {
    let mut session = with_child();
    let turned = json!({"targetInfo": {"targetId": "V1", "type": "page",
                                       "url": "chrome-extension://abcdefghijklmnop/popup.html"}});
    let filter = HiddenTargets::new(&["devtools:", "rbrowser:", "chrome-extension:"], &[]);
    // The client hears that its session ended, as Chromium would say it on the root.
    assert_eq!(
        session.read_event("Target.targetInfoChanged", &turned, Some("WATCH"), &filter),
        ToClient::Revoke {
            detach: vec!["C1".to_owned()],
            events: vec![json!({"method": "Target.detachedFromTarget",
                                "params": {"sessionId": "C1", "targetId": "V1"}})],
        }
    );
    assert!(session.children().is_empty());
    let later = answer(
        &session,
        json!({"id": 5, "sessionId": "C1", "method": "Runtime.evaluate", "params": {"expression": "chrome.runtime.id"}}),
    );
    assert_eq!(later["error"]["code"], json!(-32001));
    let again = answer(
        &session,
        json!({"id": 6, "method": "Target.attachToTarget", "params": {"targetId": "V1", "flatten": true}}),
    );
    assert_eq!(again["error"]["code"], json!(-32602));
    // The same news on the app's own connection or the client's root ends no other session.
    let mut other = with_child();
    let unrelated = json!({"targetInfo": {"targetId": "V9", "type": "page",
                                          "url": "chrome-extension://abcdefghijklmnop/x.html"}});
    assert_eq!(
        other.read_event("Target.targetInfoChanged", &unrelated, None, &filter),
        ToClient::Skip
    );
    assert_eq!(other.children(), vec!["C1".to_owned()]);
}

/// RB-090-06 (S12): a page connection whose page turns hidden ends.
#[test]
fn a_page_connection_whose_page_turns_hidden_ends() {
    let mut session = ClientSession::page("P".to_owned(), "V1".to_owned());
    let filter = HiddenTargets::new(&["devtools:", "rbrowser:", "chrome-extension:"], &[]);
    let turned = json!({"targetInfo": {"targetId": "V1", "type": "page",
                                       "url": "chrome-extension://abcdefghijklmnop/popup.html"}});
    assert_eq!(
        session.read_event("Target.targetInfoChanged", &turned, Some("WATCH"), &filter),
        ToClient::Gone
    );
    let visible =
        json!({"targetInfo": {"targetId": "V1", "type": "page", "url": "https://a.test/"}});
    let mut fine = ClientSession::page("P".to_owned(), "V1".to_owned());
    assert_eq!(
        fine.read_event("Target.targetInfoChanged", &visible, Some("WATCH"), &filter),
        ToClient::Skip
    );
}

/// RB-090-06 (S12): after the connection fell behind on the events, the targets the client
/// holds are asked for again ([`ClientSession::held_targets`]) and judged as a
/// `targetInfoChanged` would have been ([`ClientSession::revoke_hidden`]).
#[test]
fn the_held_targets_are_judged_again_after_lost_events() {
    let mut session = with_child();
    assert_eq!(session.held_targets(), vec!["V1".to_owned()]);
    let filter = HiddenTargets::new(&["devtools:", "rbrowser:", "chrome-extension:"], &[]);
    let still = json!({"targetId": "V1", "type": "page", "url": "https://a.test/next"});
    assert_eq!(session.revoke_hidden(&still, &filter), None);
    let hidden = json!({"targetId": "V1", "type": "page",
                        "url": "chrome-extension://abcdefghijklmnop/popup.html"});
    assert!(matches!(
        session.revoke_hidden(&hidden, &filter),
        Some(ToClient::Revoke { ref detach, .. }) if detach == &["C1".to_owned()]
    ));
    assert!(session.held_targets().is_empty());
    let page = ClientSession::page("P".to_owned(), "V2".to_owned());
    assert_eq!(page.held_targets(), vec!["V2".to_owned()]);
}

/// RB-090-06: a page session's request interception never holds a request for a hidden URL (an
/// extension's page, rBrowser's own): the client does not see it paused, the proxy fails it, so
/// the client can neither answer it with content of its own nor see it before the target turns
/// hidden.
#[test]
fn a_paused_request_for_a_hidden_url_is_failed_not_shown() {
    let mut session = with_child();
    let filter = HiddenTargets::new(&["devtools:", "rbrowser:", "chrome-extension:"], &[]);
    let paused = json!({"requestId": "interception-1", "frameId": "F",
                        "request": {"url": "chrome-extension://abcdefghijklmnop/popup.html",
                                    "method": "GET"}});
    assert_eq!(
        session.read_event("Fetch.requestPaused", &paused, Some("C1"), &filter),
        ToClient::Block {
            on: "C1".to_owned(),
            method: "Fetch.failRequest".to_owned(),
            params: json!({"requestId": "interception-1", "errorReason": "BlockedByClient"}),
        }
    );
    let intercepted =
        json!({"interceptionId": "id-2", "request": {"url": "rbrowser://ui/index.html"}});
    assert_eq!(
        session.read_event(
            "Network.requestIntercepted",
            &intercepted,
            Some("C1"),
            &filter
        ),
        ToClient::Block {
            on: "C1".to_owned(),
            method: "Network.continueInterceptedRequest".to_owned(),
            params: json!({"interceptionId": "id-2", "errorReason": "BlockedByClient"}),
        }
    );
    let web = json!({"requestId": "interception-3", "request": {"url": "https://a.test/x.js"}});
    assert!(matches!(
        session.read_event("Fetch.requestPaused", &web, Some("C1"), &filter),
        ToClient::Forward(_)
    ));
    // Another client's paused request is not this client's to fail.
    assert_eq!(
        session.read_event("Fetch.requestPaused", &paused, Some("OTHER"), &filter),
        ToClient::Skip
    );
}
