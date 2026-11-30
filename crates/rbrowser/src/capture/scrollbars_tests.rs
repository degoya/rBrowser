use std::sync::Arc;

use base64::Engine as _;
use serde_json::{Value, json};

use super::*;
use crate::capture::cdp::{CaptureTarget, Shot, capture};
use crate::capture::scripted::Scripted;

const PNG: &[u8] = b"\x89PNG fake";

fn target(mobile: bool) -> CaptureTarget {
    CaptureTarget {
        session: "S1".to_owned(),
        metrics: json!({
            "width": 1920, "height": 900, "deviceScaleFactor": 1.0, "mobile": mobile, "scale": 0.5
        }),
        height: 900,
        dpr: 1.0,
        hidden: false,
    }
}

fn browser() -> (Arc<Scripted>, Arc<crate::cdp::CdpRouter>) {
    let (script, router) = Scripted::connect();
    script.answer(
        "Page.getLayoutMetrics",
        json!({
            "cssVisualViewport": { "pageX": 0.0, "pageY": 0.0 },
            "cssLayoutViewport": { "pageX": 0.0, "pageY": 0.0 },
            "cssContentSize": { "width": 1920.0, "height": 3000.0 }
        }),
    );
    script.answer(
        "Page.captureScreenshot",
        json!({ "data": base64::engine::general_purpose::STANDARD.encode(PNG) }),
    );
    (script, router)
}

fn hidden_calls(script: &Scripted) -> Vec<Value> {
    script
        .params("Emulation.setScrollbarsHidden")
        .into_iter()
        .map(|params| params["hidden"].clone())
        .collect()
}

#[test]
fn only_a_desktop_view_shows_scrollbars_a_capture_hides() {
    assert!(shown(&target(false).metrics));
    assert!(!shown(&target(true).metrics), "a mobile view has none");
    assert!(shown(&json!({ "width": 800 })), "no flag: a desktop view");
    assert!(
        !shown(&json!({ "width": 767, "mobile": false })),
        "narrow: laid out as a phone"
    );
    assert!(shown(&json!({ "width": 768, "mobile": false })));
    assert!(
        shown(&json!({ "mobile": false })),
        "no width: a desktop view"
    );
}

#[tokio::test]
async fn a_desktop_views_shot_hides_the_scrollbars_and_shows_them_again() {
    // RB-099-35, the owner's decision: the view keeps its scrollbars, no screenshot has one.
    for shot in [Shot::Viewport, Shot::FullPage] {
        let (script, router) = browser();
        let restore = || Some(target(false).metrics);
        capture(&router, &target(false), &shot, 1.0, &restore)
            .await
            .expect("captured");
        assert_eq!(hidden_calls(&script), [json!(true), json!(false)]);
        let methods = script.methods();
        let hidden = methods
            .iter()
            .position(|method| method == "Emulation.setScrollbarsHidden");
        let shown = methods
            .iter()
            .rposition(|method| method == "Emulation.setScrollbarsHidden");
        let first_shot = methods
            .iter()
            .position(|method| method == "Page.captureScreenshot");
        let last_shot = methods
            .iter()
            .rposition(|method| method == "Page.captureScreenshot");
        let measured = methods
            .iter()
            .position(|method| method == "Page.getLayoutMetrics");
        assert!(
            hidden < measured,
            "hidden before the page is measured: {methods:?}"
        );
        assert!(hidden < first_shot && last_shot < shown, "{methods:?}");
        for call in script.sent() {
            if call["method"] == "Emulation.setScrollbarsHidden" {
                assert_eq!(call["sessionId"], "S1");
            }
        }
    }
}

#[tokio::test]
async fn a_failed_shot_still_shows_the_scrollbars_again() {
    let (script, router) = browser();
    script.fail("Page.captureScreenshot", "boom");
    let restore = || Some(target(false).metrics);
    let result = capture(&router, &target(false), &Shot::FullPage, 1.0, &restore).await;
    assert!(result.is_err());
    assert_eq!(hidden_calls(&script), [json!(true), json!(false)]);
}

#[tokio::test]
async fn a_browser_without_the_call_still_captures() {
    let (script, router) = browser();
    script.fail(
        "Emulation.setScrollbarsHidden",
        "'Emulation.setScrollbarsHidden' wasn't found",
    );
    let restore = || Some(target(false).metrics);
    let png = capture(&router, &target(false), &Shot::Viewport, 1.0, &restore)
        .await
        .expect("captured anyway");
    assert_eq!(png, PNG);
}

#[tokio::test]
async fn a_mobile_view_has_hidden_scrollbars_already() {
    let (script, router) = browser();
    let restore = || Some(target(true).metrics);
    capture(&router, &target(true), &Shot::FullPage, 1.0, &restore)
        .await
        .expect("captured");
    assert!(hidden_calls(&script).is_empty());
}

#[tokio::test]
async fn the_scrollbars_follow_the_views_breakpoint_at_the_end_of_the_capture() {
    // The breakpoint turned mobile while the capture ran: the host hid them, they stay hidden.
    let (script, router) = browser();
    let restore = || Some(target(true).metrics);
    capture(&router, &target(false), &Shot::Viewport, 1.0, &restore)
        .await
        .expect("captured");
    assert_eq!(hidden_calls(&script), [json!(true)]);
    // A view gone by then gets nothing back.
    let (script, router) = browser();
    let gone = || -> Option<Value> { None };
    capture(&router, &target(false), &Shot::Viewport, 1.0, &gone)
        .await
        .expect("captured");
    assert_eq!(hidden_calls(&script), [json!(true)]);
}
