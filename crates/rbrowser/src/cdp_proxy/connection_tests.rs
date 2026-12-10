//! The connection's own watch over the targets (RB-090-06, S12), end to end over a real socket
//! and the fake browser.

use std::time::Duration;

use futures_util::StreamExt as _;
use rb_cdp::{ClientSession, FromClient};
use serde_json::{Value, json};

use super::recheck;
use crate::cdp::fake::FakeBrowser;
use crate::cdp_proxy::server::tests::{TOKEN, Ws, ask, browser_url, connect, setup};
use crate::test_support::until_2s as until;

const EXTENSION_PAGE: &str = "chrome-extension://abcdefghijklmnopabcdefghijklmnop/popup.html";

/// The next event `method` on `ws`, skipping the others.
async fn next_event(ws: &mut Ws, method: &str) -> Value {
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .expect("an event in time")
            .expect("open")
            .expect("no error");
        let message: Value = serde_json::from_str(frame.to_text().expect("text")).expect("json");
        if message["method"] == method {
            return message;
        }
    }
}

/// A view the client attached that navigates to an extension's page is taken from it: the
/// browser says so on the connection's watch session, the child session is detached and the
/// client's next call on it is refused.
#[tokio::test]
async fn a_held_view_navigated_to_an_extension_page_is_taken_from_the_client() {
    let setup = setup();
    let mut ws = connect(&browser_url(&setup), Some(TOKEN))
        .await
        .expect("connects");
    let attached = ask(
        &mut ws,
        json!({"id": 1, "method": "Target.attachToTarget", "params": {"targetId": "V1", "flatten": true}}),
    )
    .await;
    let child = attached["result"]["sessionId"]
        .as_str()
        .expect("a session")
        .to_owned();
    let watching = setup.fake.sent("Target.setDiscoverTargets");
    assert_eq!(watching.len(), 1, "the connection watches the targets");
    let watch = watching[0]["sessionId"].clone();
    assert_ne!(watch, json!(child));
    setup.fake.emit(
        json!({"method": "Target.targetInfoChanged", "sessionId": watch,
        "params": {"targetInfo": {"targetId": "V1", "type": "page",
                                  "url": EXTENSION_PAGE}}}),
    );
    // The client hears that its session ended (the browser's own event names a hidden target).
    let detached = next_event(&mut ws, "Target.detachedFromTarget").await;
    assert_eq!(
        detached["params"],
        json!({"sessionId": child, "targetId": "V1"})
    );
    until(|| {
        setup
            .fake
            .sent("Target.detachFromTarget")
            .iter()
            .any(|message| message["params"]["sessionId"] == child.as_str())
    })
    .await;
    let refused = ask(
        &mut ws,
        json!({"id": 2, "sessionId": child, "method": "Runtime.evaluate", "params": {"expression": "chrome.runtime.id"}}),
    )
    .await;
    assert_eq!(refused["error"]["code"], json!(-32001));
}

/// A browser client holding the child session `C1` on `V1`.
fn holding_v1() -> ClientSession {
    let mut client = ClientSession::browser("ROOT".to_owned());
    let message = json!({"id": 1, "method": "Target.attachToTarget",
                         "params": {"targetId": "V1", "flatten": true}});
    let no_scale = |_: &str| -> Option<f64> { None };
    let FromClient::Call(attach) = client.read_message(&message.to_string(), &no_scale) else {
        panic!("an attach call");
    };
    client.answer(
        &attach,
        Ok(json!({"sessionId": "C1"})),
        crate::devtools::hidden::filter(),
    );
    client
}

/// RB-090-06 (S12): when the connection fell behind and events were dropped - a
/// `targetInfoChanged` among them - the held targets are asked for again: one that turned hidden
/// is taken from the client with its `Target.detachedFromTarget`, a page connection's ends.
#[tokio::test]
async fn after_dropped_events_the_held_targets_are_judged_again() {
    let (fake, router) = FakeBrowser::connect();
    fake.add_target("V1", "https://a.test/");
    let filter = crate::devtools::hidden::filter();
    let mut client = holding_v1();
    let mut outbox = Vec::new();
    assert!(!recheck(&router, &mut client, filter, &mut outbox).await);
    assert_eq!(client.children(), vec!["C1".to_owned()]);
    assert!(outbox.is_empty());

    fake.set_target_url("V1", EXTENSION_PAGE);
    assert!(!recheck(&router, &mut client, filter, &mut outbox).await);
    assert!(client.children().is_empty());
    assert_eq!(
        outbox,
        vec![json!({"method": "Target.detachedFromTarget",
                    "params": {"sessionId": "C1", "targetId": "V1"}})]
    );
    until(|| {
        fake.sent("Target.detachFromTarget")
            .iter()
            .any(|message| message["params"]["sessionId"] == "C1")
    })
    .await;

    let mut page = ClientSession::page("P".to_owned(), "V1".to_owned());
    assert!(
        recheck(&router, &mut page, filter, &mut outbox).await,
        "the page connection ends"
    );
}
