//! The lazy-loading pre-pass inside a capture over CDP (`crate::capture::cdp::capture_in`).

use std::sync::Arc;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::capture::cdp::{CaptureTarget, Shot, capture_in};
use crate::capture::scripted::Scripted;
use crate::cdp::CdpRouter;

fn target() -> CaptureTarget {
    CaptureTarget {
        session: "S1".to_owned(),
        metrics: json!({ "width": 393, "height": 852, "deviceScaleFactor": 1.0, "mobile": true }),
        height: 852,
        dpr: 1.0,
        hidden: false,
    }
}

fn host_metrics() -> Option<Value> {
    Some(target().metrics)
}

/// A page of 4000 CSS px scrolled to 120 whose every script answers the same position and
/// `pending` images still loading (it never scrolls, so its five sections are clips beyond the
/// viewport); shots are a PNG of one viewport, 1 x 852.
fn browser(pending: u32) -> (Arc<Scripted>, Arc<CdpRouter>) {
    let (script, router) = Scripted::connect();
    script.answer(
        "Page.getFrameTree",
        json!({ "frameTree": { "frame": { "id": "F1" } } }),
    );
    script.answer(
        "Page.createIsolatedWorld",
        json!({ "executionContextId": 42 }),
    );
    script.answer(
        "Runtime.evaluate",
        json!({ "result": { "type": "object", "value": {
            "x": 0, "y": 120, "height": 4000, "viewport": 852, "pending": pending
        } } }),
    );
    script.answer(
        "Page.getLayoutMetrics",
        json!({
            "cssVisualViewport": { "pageX": 0.0, "pageY": 120.0 },
            "cssLayoutViewport": { "pageX": 0.0, "pageY": 120.0 },
            "cssContentSize": { "width": 393.0, "height": 4000.0 }
        }),
    );
    let image = rb_visual::Rgba::new(1, 852, [1, 2, 3, 255]).expect("small");
    let png = rb_visual::encode_png(&image).expect("encoded");
    script.answer(
        "Page.captureScreenshot",
        json!({ "data": base64::engine::general_purpose::STANDARD.encode(png) }),
    );
    (script, router)
}

fn expressions(script: &Scripted) -> Vec<String> {
    script
        .params("Runtime.evaluate")
        .iter()
        .filter_map(|params| params["expression"].as_str().map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn a_full_page_is_walked_before_it_is_measured_and_put_back_after_the_restore() {
    let (script, router) = browser(0);
    let png = capture_in(
        &router,
        &target(),
        &Shot::FullPage,
        1.0,
        &host_metrics,
        None,
    )
    .await
    .expect("captured");
    assert!(!rb_visual::images_pending(&png));
    let methods = script.methods();
    let first = |name: &str| methods.iter().position(|method| method == name);
    let last = |name: &str| methods.iter().rposition(|method| method == name);
    // In rBrowser's capture world, every script awaited.
    assert!(first("Page.createIsolatedWorld") < first("Runtime.evaluate"));
    for params in script.params("Runtime.evaluate") {
        assert_eq!(params["contextId"], 42);
        assert_eq!(params["awaitPromise"], true);
    }
    // Walked and waited for before the page is measured for the plan...
    let measured = first("Page.getLayoutMetrics");
    let walked = methods
        .iter()
        .enumerate()
        .filter(|(_, method)| *method == "Runtime.evaluate")
        .map(|(at, _)| at)
        .filter(|at| Some(*at) < measured)
        .count();
    // The read, the stops at 0 and 852 (the page stays at 120), the way back, the images.
    assert_eq!(walked, 5, "{methods:?}");
    // At the breakpoint's height already: the viewport is never overridden (RB-099-41)...
    assert!(
        first("Emulation.setDeviceMetricsOverride").is_none(),
        "{methods:?}"
    );
    // ...and the page is scrolled back after the last shot.
    assert!(last("Page.captureScreenshot") < last("Runtime.evaluate"));
    assert_eq!(methods.last().map(String::as_str), Some("Runtime.evaluate"));
    let scripts = expressions(&script);
    let back = scripts.last().expect("the put back");
    assert!(back.contains("top:120,"), "{back}");
    assert!(back.contains(r#""ms":1000}"#), "{back}");
    assert!(
        scripts[3].contains(r#""ms":10000}"#),
        "the marker over the shot"
    );
    assert!(scripts[4].contains("document.images"));
    // The walk; what an earlier capture left shown; five section scrolls, the fixed elements
    // hidden after each from the second on; them shown again; the put back.
    assert_eq!(scripts.len(), 17, "{scripts:?}");
    let show = "delete globalThis[key]";
    assert!(scripts[5].contains(show), "{}", scripts[5]);
    for hide in [8, 10, 12, 14] {
        assert!(
            scripts[hide].contains("getComputedStyle"),
            "{}",
            scripts[hide]
        );
    }
    assert!(scripts[15].contains(show), "{}", scripts[15]);
}

#[tokio::test]
async fn a_full_page_settles_and_is_measured_once_at_the_breakpoints_height() {
    // RB-099-41: the viewport never grows, so nothing settles again or is planned again after it.
    let (script, router) = browser(0);
    script.answer_in_turn(
        "Page.getLayoutMetrics",
        vec![layout(4000.0), layout(6000.0)],
    );
    capture_in(
        &router,
        &target(),
        &Shot::FullPage,
        1.0,
        &host_metrics,
        None,
    )
    .await
    .expect("captured");
    let settles = expressions(&script)
        .iter()
        .filter(|expression| expression.contains("getAnimations"))
        .count();
    assert_eq!(settles, 1, "after the way back only");
    assert_eq!(script.params("Page.getLayoutMetrics").len(), 1);
    // Five sections of the page measured first: 4 x 852 and the 592 left.
    let heights: Vec<Value> = script
        .params("Page.captureScreenshot")
        .iter()
        .map(|shot| shot["clip"]["height"].clone())
        .collect();
    assert_eq!(
        heights,
        [
            json!(852.0),
            json!(852.0),
            json!(852.0),
            json!(852.0),
            json!(592.0)
        ]
    );
}

/// `Page.getLayoutMetrics` of a page `height` CSS px tall at a ratio of 1, scrolled to 120.
fn layout(height: f64) -> Value {
    json!({
        "cssVisualViewport": { "pageX": 0.0, "pageY": 120.0 },
        "cssLayoutViewport": { "pageX": 0.0, "pageY": 120.0 },
        "cssContentSize": { "width": 393.0, "height": height },
        "contentSize": { "width": 393.0, "height": height }
    })
}

#[tokio::test]
async fn images_still_loading_mark_the_png_and_the_capture_goes_on() {
    let (script, router) = browser(3);
    let png = capture_in(
        &router,
        &target(),
        &Shot::FullPage,
        1.0,
        &host_metrics,
        None,
    )
    .await
    .expect("captured anyway");
    assert!(rb_visual::images_pending(&png));
    assert_eq!(rb_visual::png_size(&png), Some((1, 4000)));
    assert_eq!(script.params("Page.captureScreenshot").len(), 5);
}

#[tokio::test]
async fn the_sync_agents_world_is_used_when_the_view_has_one() {
    let (script, router) = browser(0);
    capture_in(
        &router,
        &target(),
        &Shot::FullPage,
        1.0,
        &host_metrics,
        Some(("A1".to_owned(), 7)),
    )
    .await
    .expect("captured");
    assert!(script.params("Page.createIsolatedWorld").is_empty());
    let evaluations: Vec<Value> = script
        .sent()
        .into_iter()
        .filter(|message| message["method"] == "Runtime.evaluate")
        .collect();
    assert!(!evaluations.is_empty());
    for message in evaluations {
        assert_eq!(message["sessionId"], "A1");
        assert_eq!(message["params"]["contextId"], 7);
    }
}

#[tokio::test]
async fn a_stale_agent_world_falls_back_to_the_capture_world() {
    // Right after a navigation the agent's context is gone: its first script fails.
    let (script, router) = browser(0);
    script.fail_in(
        "Runtime.evaluate",
        "A1",
        "Cannot find context with specified id",
    );
    let png = capture_in(
        &router,
        &target(),
        &Shot::FullPage,
        1.0,
        &host_metrics,
        Some(("A1".to_owned(), 7)),
    )
    .await
    .expect("captured");
    assert!(
        !rb_visual::images_pending(&png),
        "walked in the capture world"
    );
    let evaluations: Vec<Value> = script
        .sent()
        .into_iter()
        .filter(|message| message["method"] == "Runtime.evaluate")
        .collect();
    assert_eq!(evaluations[0]["sessionId"], "A1", "the agent's world first");
    let fallback = &evaluations[1..];
    // The read, two stops, the way back, the settle, the show of what an earlier capture left,
    // five section scrolls, four hides after them, the show, the put back.
    assert_eq!(fallback.len(), 17, "{evaluations:?}");
    for message in fallback {
        assert_eq!(message["sessionId"], "S1");
        assert_eq!(message["params"]["contextId"], 42);
    }
    assert_eq!(script.params("Page.createIsolatedWorld").len(), 1);
}

#[tokio::test]
async fn a_prepass_that_cannot_run_marks_the_capture() {
    let (script, router) = browser(0);
    script.fail("Runtime.evaluate", "Execution context was destroyed");
    let png = capture_in(
        &router,
        &target(),
        &Shot::FullPage,
        1.0,
        &host_metrics,
        Some(("A1".to_owned(), 7)),
    )
    .await
    .expect("captured anyway");
    assert!(rb_visual::images_pending(&png));
    // Nothing to scroll: the page beyond the viewport, in one texture-sized section (4000 CSS px).
    let shots = script.params("Page.captureScreenshot");
    assert_eq!(shots.len(), 1);
    assert!(
        shots
            .iter()
            .all(|shot| shot["captureBeyondViewport"] == true)
    );
    // Tried in both worlds, nothing to scroll, hide or put back.
    assert_eq!(script.params("Runtime.evaluate").len(), 2);
    // Without any isolated world the capture is marked as well.
    let (script, router) = browser(0);
    script.fail("Page.createIsolatedWorld", "no frame");
    let png = capture_in(
        &router,
        &target(),
        &Shot::FullPage,
        1.0,
        &host_metrics,
        None,
    )
    .await
    .expect("captured anyway");
    assert!(rb_visual::images_pending(&png));
    assert!(script.params("Runtime.evaluate").is_empty());
}

#[tokio::test]
async fn a_viewport_or_element_shot_has_no_prepass() {
    let (script, router) = browser(0);
    script.answer("DOM.getDocument", json!({ "root": { "nodeId": 1 } }));
    script.answer("DOM.querySelector", json!({ "nodeId": 7 }));
    script.answer(
        "DOM.getBoxModel",
        json!({ "model": { "border": [0.0, 0.0, 10.0, 0.0, 10.0, 10.0, 0.0, 10.0] } }),
    );
    let element = Shot::Element {
        selector: "#a".to_owned(),
        padding: 0,
    };
    for shot in [Shot::Viewport, element] {
        capture_in(
            &router,
            &target(),
            &shot,
            1.0,
            &host_metrics,
            Some(("A1".to_owned(), 7)),
        )
        .await
        .expect("captured");
    }
    assert!(script.params("Runtime.evaluate").is_empty());
    assert!(script.params("Page.getFrameTree").is_empty());
}
