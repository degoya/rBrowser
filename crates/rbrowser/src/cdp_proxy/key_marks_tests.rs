//! RB-100-18: a key a CDP proxy client sends into a view is in flight - marked for the view's
//! key handler - from before the proxy writes it to the pipe until the browser answered.

use std::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use crate::cdp_proxy::server::tests::{TOKEN, connect, setup};
use crate::test_support::until_2s as until;

fn views() -> Vec<String> {
    vec!["V1".to_owned(), "V2".to_owned()]
}

#[tokio::test]
async fn a_key_a_client_sends_into_a_view_is_marked_until_answered() {
    let setup = setup();
    let page = format!("ws://127.0.0.1:{}/devtools/page/V1", setup.port());
    let mut ws = connect(&page, Some(TOKEN)).await.expect("connects");
    setup.fake.hold("Input.dispatchKeyEvent", None);
    let key = json!({"id": 7, "method": "Input.dispatchKeyEvent",
        "params": {"type": "rawKeyDown", "key": "3", "code": "Digit3", "modifiers": 10}});
    ws.send(Message::text(key.to_string()))
        .await
        .expect("sends");
    until(|| !setup.fake.sent("Input.dispatchKeyEvent").is_empty()).await;
    let marks = setup.router().key_marks();
    assert!(marks.marks_view(Some("V1"), &views()), "the client's view");
    assert!(!marks.marks_view(Some("V2"), &views()), "not another view");
    setup.fake.release();
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .expect("an answer in time")
            .expect("open")
            .expect("no error");
        let answer: Value = serde_json::from_str(frame.to_text().expect("text")).expect("json");
        if answer["id"] == 7 {
            break;
        }
    }
    assert!(marks.is_idle(), "the answer ends the mark");
}

/// A client's key left unanswered when the browser's connection closes leaves no mark behind
/// (a lost answer: `crate::cdp::key_marks`'s tests, the router's timeout).
#[tokio::test]
async fn a_closed_connection_ends_a_clients_mark() {
    let setup = setup();
    let page = format!("ws://127.0.0.1:{}/devtools/page/V1", setup.port());
    let mut ws = connect(&page, Some(TOKEN)).await.expect("connects");
    setup.fake.hold("Input.dispatchKeyEvent", None);
    let key = json!({"id": 1, "method": "Input.dispatchKeyEvent", "params": {"type": "keyUp"}});
    ws.send(Message::text(key.to_string()))
        .await
        .expect("sends");
    until(|| !setup.router().key_marks().is_idle()).await;
    setup.router().on_closed();
    until(|| setup.router().key_marks().is_idle()).await;
}
