use std::sync::Arc;
use std::time::Duration;

use rb_engine::EngineError;
use serde_json::json;

use super::*;
use crate::cdp::fake::FakeBrowser;
use crate::cdp::{CdpRouter, CdpTransport};

/// A transport that never answers: the browser lost the call.
struct Silent;

impl CdpTransport for Silent {
    fn send(&self, _frame: Vec<u8>) -> Result<(), EngineError> {
        Ok(())
    }
}

fn views() -> Vec<String> {
    vec!["T1".to_owned(), "T2".to_owned()]
}

/// The key methods that pass the browser's keyboard path; text and IME input do not.
#[test]
fn only_a_dispatched_key_is_a_key_method() {
    assert!(is_key_method("Input.dispatchKeyEvent"));
    for method in [
        "Input.insertText",
        "Input.imeSetComposition",
        "Input.dispatchMouseEvent",
        "Runtime.evaluate",
    ] {
        assert!(!is_key_method(method), "{method}");
    }
}

#[test]
fn a_key_in_flight_marks_the_view_of_its_session_until_it_ends() {
    let marks = KeyMarks::default();
    marks.attached("S1", "T1");
    assert!(marks.is_idle());
    let mark = marks.begin(1, Some("S1"));
    assert!(!marks.is_idle());
    assert!(marks.marks_view(Some("T1"), &views()));
    assert!(
        !marks.marks_view(Some("T2"), &views()),
        "another view types on"
    );
    drop(mark);
    assert!(marks.is_idle());
    assert!(!marks.marks_view(Some("T1"), &views()));
}

#[test]
fn keys_in_flight_count_each() {
    let marks = KeyMarks::default();
    marks.attached("S1", "T1");
    marks.attached("P7", "T1");
    let first = marks.begin(1, Some("S1"));
    let second = marks.begin(2, Some("P7"));
    drop(first);
    assert!(
        marks.marks_view(Some("T1"), &views()),
        "the second key is still out"
    );
    drop(second);
    assert!(!marks.marks_view(Some("T1"), &views()));
}

/// A key whose session cannot be placed on one view - unknown, the browser target, a frame or
/// worker that is no view's page - marks every view while it is out (secure over precise).
#[test]
fn a_key_that_cannot_be_placed_marks_every_view() {
    let marks = KeyMarks::default();
    marks.attached("F1", "IFRAME");
    for session in [Some("UNKNOWN"), None, Some("F1")] {
        let mark = marks.begin(1, session);
        assert!(marks.marks_view(Some("T1"), &views()), "{session:?}");
        assert!(marks.marks_view(Some("T2"), &views()), "{session:?}");
        assert!(marks.marks_view(None, &views()), "{session:?}");
        drop(mark);
    }
}

#[test]
fn attach_and_detach_events_place_sessions() {
    let marks = KeyMarks::default();
    marks.observe(
        "Target.attachedToTarget",
        &json!({"sessionId": "A1", "targetInfo": {"targetId": "T2", "type": "page"}}),
    );
    let mark = marks.begin(1, Some("A1"));
    assert!(marks.marks_view(Some("T2"), &views()));
    assert!(!marks.marks_view(Some("T1"), &views()));
    marks.observe("Target.detachedFromTarget", &json!({"sessionId": "A1"}));
    // Detached, the session is no view's any more: its key marks every view.
    assert!(marks.marks_view(Some("T1"), &views()));
    drop(mark);
    assert!(marks.is_idle());
}

/// The core's send path: the router marks a key before it writes it and unmarks it with the
/// answer; a mouse event or text marks nothing.
#[tokio::test]
async fn the_router_marks_a_key_until_its_answer() {
    let (fake, router) = FakeBrowser::connect();
    fake.add_target("T1", "about:blank#rb-view-1");
    let attached = router
        .call(
            "Target.attachToTarget",
            json!({"targetId": "T1", "flatten": true}),
            None,
        )
        .await
        .expect("attached");
    let session = attached["sessionId"]
        .as_str()
        .expect("a session")
        .to_owned();
    fake.hold("Input.dispatchKeyEvent", None);
    let key = {
        let (router, session) = (router.clone(), session.clone());
        tokio::spawn(async move {
            router
                .call(
                    "Input.dispatchKeyEvent",
                    json!({"type": "rawKeyDown", "key": "3", "modifiers": 10}),
                    Some(&session),
                )
                .await
        })
    };
    until(|| !fake.sent("Input.dispatchKeyEvent").is_empty()).await;
    assert!(
        router.key_marks().marks_view(Some("T1"), &views()),
        "marked while the browser handles it"
    );
    assert!(!router.key_marks().marks_view(Some("T2"), &views()));
    fake.release();
    key.await.expect("ran").expect("answered");
    assert!(router.key_marks().is_idle());
    for method in ["Input.dispatchMouseEvent", "Input.insertText"] {
        fake.hold(method, None);
        let call = {
            let (router, session) = (router.clone(), session.clone());
            let method = method.to_owned();
            tokio::spawn(async move { router.call(&method, json!({}), Some(&session)).await })
        };
        until(|| !fake.sent(method).is_empty()).await;
        assert!(router.key_marks().is_idle(), "{method} marks nothing");
        fake.release();
        call.await.expect("ran").expect("answered");
    }
}

/// A lost answer does not keep the mark: the call gives up after its timeout, and the mark
/// goes with it.
#[tokio::test(start_paused = true)]
async fn a_lost_answer_gives_the_mark_up() {
    let router = CdpRouter::new(Arc::new(Silent));
    router.on_message(json!({"method": "Target.attachedToTarget",
        "params": {"sessionId": "S1", "targetInfo": {"targetId": "T1", "type": "page"}}}));
    let key = {
        let router = router.clone();
        tokio::spawn(async move {
            router
                .call(
                    "Input.dispatchKeyEvent",
                    json!({"type": "keyUp"}),
                    Some("S1"),
                )
                .await
        })
    };
    until(|| !router.key_marks().is_idle()).await;
    assert!(router.key_marks().marks_view(Some("T1"), &views()));
    tokio::time::advance(Duration::from_secs(31)).await;
    assert!(
        key.await.expect("ran").is_err(),
        "no answer within the timeout"
    );
    assert!(router.key_marks().is_idle());
}

/// A closed connection fails the call and ends its mark; a cancelled call ends it too.
#[tokio::test]
async fn a_closed_connection_or_a_dropped_call_ends_the_mark() {
    let router = CdpRouter::new(Arc::new(Silent));
    let key = {
        let router = router.clone();
        tokio::spawn(async move {
            router
                .call(
                    "Input.dispatchKeyEvent",
                    json!({"type": "keyUp"}),
                    Some("S1"),
                )
                .await
        })
    };
    until(|| !router.key_marks().is_idle()).await;
    router.on_closed();
    assert!(matches!(key.await.expect("ran"), Err(EngineError::Closed)));
    assert!(router.key_marks().is_idle());

    let router = CdpRouter::new(Arc::new(Silent));
    let key = {
        let router = router.clone();
        tokio::spawn(async move {
            router
                .call(
                    "Input.dispatchKeyEvent",
                    json!({"type": "keyUp"}),
                    Some("S1"),
                )
                .await
        })
    };
    until(|| !router.key_marks().is_idle()).await;
    key.abort();
    assert!(key.await.is_err(), "cancelled");
    assert!(router.key_marks().is_idle());
}

/// Lets the spawned tasks run until `done` holds (or fails the test after a bounded wait).
async fn until(mut done: impl FnMut() -> bool) {
    for _ in 0..400 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("condition not reached");
}
