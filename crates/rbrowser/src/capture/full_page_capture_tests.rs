//! A full page over CDP at the breakpoint's height (RB-099-41): the viewport is never overridden
//! above it, the sections are scrolled into view in order and taken there, and the fixed and
//! sticky elements are hidden from the second on and shown again - also after a failed shot and
//! after a capture dropped mid-way.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::*;
use crate::capture::scripted::Scripted;
use crate::cdp::{CdpRouter, lock};

/// A view 1280 CSS px wide in a cell 600 CSS px tall; its breakpoint is 800 tall.
fn target() -> CaptureTarget {
    CaptureTarget {
        session: "S1".to_owned(),
        metrics: json!({ "width": 1280, "height": 600, "deviceScaleFactor": 1.0, "mobile": true }),
        height: 800,
        dpr: 1.0,
        hidden: false,
    }
}

fn host_metrics() -> Option<Value> {
    Some(target().metrics)
}

/// The scroll top a step script scrolls to; `None` for every other script.
fn top_of(expression: &str) -> Option<f64> {
    let after = expression.split_once("window.scrollTo(")?.1;
    let top = after.split_once("top:")?.1;
    top.split(',').next()?.parse().ok()
}

/// A page of 2000 CSS px in a viewport of 800, scrolled to 120, that scrolls as far as it can;
/// each shot answers one viewport (1 x 800). Its position is the second value.
fn browser() -> (Arc<Scripted>, Arc<CdpRouter>, Arc<Mutex<f64>>) {
    let (script, router) = Scripted::connect();
    script.answer(
        "Page.getFrameTree",
        json!({ "frameTree": { "frame": { "id": "F1" } } }),
    );
    script.answer(
        "Page.createIsolatedWorld",
        json!({ "executionContextId": 42 }),
    );
    let at = Arc::new(Mutex::new(120.0));
    let page = at.clone();
    script.answer_with("Runtime.evaluate", move |message| {
        let expression = message["params"]["expression"].as_str().unwrap_or_default();
        if let Some(top) = top_of(expression) {
            *lock(&page) = top.clamp(0.0, 1200.0);
        }
        let y = *lock(&page);
        Ok(json!({ "result": { "type": "object", "value": {
            "x": 0, "y": y, "height": 2000, "viewport": 800, "pending": 0,
            "hidden": 1, "shown": 1
        } } }))
    });
    script.answer(
        "Page.getLayoutMetrics",
        json!({
            "cssVisualViewport": { "pageX": 0.0, "pageY": 120.0, "clientHeight": 800.0 },
            "cssLayoutViewport": { "pageX": 0.0, "pageY": 120.0 },
            "cssContentSize": { "width": 1280.0, "height": 2000.0 },
            "contentSize": { "width": 1280.0, "height": 2000.0 }
        }),
    );
    script.answer("Page.captureScreenshot", shot_png());
    (script, router, at)
}

fn shot_png() -> Value {
    let image = rb_visual::Rgba::new(1, 800, [1, 2, 3, 255]).expect("small");
    let png = rb_visual::encode_png(&image).expect("encoded");
    json!({ "data": base64::engine::general_purpose::STANDARD.encode(png) })
}

/// What the capture did from the page's measure on, one line per message that counts.
fn after_the_measure(script: &Scripted) -> Vec<String> {
    let sent = script.sent();
    let start = sent
        .iter()
        .position(|message| message["method"] == "Page.getLayoutMetrics")
        .expect("measured");
    let number = |value: &Value| value.as_f64().map_or("?".to_owned(), |n| n.to_string());
    sent[start + 1..]
        .iter()
        .filter_map(|message| {
            let params = &message["params"];
            match message["method"].as_str().unwrap_or_default() {
                "Runtime.evaluate" => {
                    let expression = params["expression"].as_str().unwrap_or_default();
                    if expression.contains("getAttribute('style')") {
                        Some("hide".to_owned())
                    } else if expression.contains("removeAttribute('style')") {
                        Some("show".to_owned())
                    } else if let Some(top) = top_of(expression) {
                        let marker = if expression.contains(r#""ms":10000}"#) {
                            "scroll"
                        } else {
                            "put back"
                        };
                        Some(format!("{marker} {top}"))
                    } else {
                        Some("script".to_owned())
                    }
                }
                "Page.captureScreenshot" => Some(format!(
                    "shot {} {} {}",
                    number(&params["clip"]["y"]),
                    number(&params["clip"]["height"]),
                    params["captureBeyondViewport"]
                )),
                "Emulation.setDeviceMetricsOverride" => {
                    Some(format!("metrics {}", number(&params["height"])))
                }
                _ => None,
            }
        })
        .collect()
}

#[tokio::test]
async fn the_viewport_stays_the_breakpoints_and_each_section_is_taken_at_its_offset() {
    let (script, router, at) = browser();
    let png = capture(&router, &target(), &Shot::FullPage, 1.0, &host_metrics)
        .await
        .expect("captured");
    // Never a viewport above the breakpoint's height: its own 800 instead of the cell's 600, then
    // the cell's again.
    let heights: Vec<f64> = script
        .params("Emulation.setDeviceMetricsOverride")
        .iter()
        .filter_map(|params| params["height"].as_f64())
        .collect();
    assert_eq!(heights, [800.0, 600.0]);
    assert_eq!(
        after_the_measure(&script),
        [
            "show",
            "scroll 0",
            "shot 0 800 false",
            "scroll 800",
            "hide",
            "shot 800 800 false",
            "scroll 1600",
            "hide",
            "shot 1600 400 false",
            "show",
            "metrics 600",
            "put back 120",
        ]
    );
    assert_eq!(*lock(&at), 120.0, "where it was");
    assert_eq!(rb_visual::png_size(&png), Some((1, 2000)));
    assert_eq!(rb_visual::page_height(&png), Some(2000));
    assert!(!rb_visual::images_pending(&png));
    // Every script in the capture world.
    for params in script.params("Runtime.evaluate") {
        assert_eq!(params["contextId"], 42);
    }
}

#[tokio::test]
async fn a_failed_section_still_shows_the_fixed_elements_and_puts_the_page_back() {
    let (script, router, at) = browser();
    let shots = AtomicUsize::new(0);
    let answer = shot_png();
    script.answer_with("Page.captureScreenshot", move |_| {
        if shots.fetch_add(1, Ordering::SeqCst) == 1 {
            Err("boom".to_owned())
        } else {
            Ok(answer.clone())
        }
    });
    let error = capture(&router, &target(), &Shot::FullPage, 1.0, &host_metrics)
        .await
        .expect_err("the second section fails");
    assert!(error.to_string().contains("boom"), "{error}");
    assert_eq!(
        after_the_measure(&script),
        [
            "show",
            "scroll 0",
            "shot 0 800 false",
            "scroll 800",
            "hide",
            "shot 800 800 false",
            "show",
            "metrics 600",
            "put back 120",
        ]
    );
    assert_eq!(*lock(&at), 120.0);
}

#[tokio::test(start_paused = true)]
async fn a_capture_dropped_mid_way_shows_the_fixed_elements_and_puts_the_page_back() {
    // Code review, wave 099-w45: a sitemap shot over its deadline (or an MCP client that gave up)
    // drops the capture - the page must not keep its header hidden and stay at its end.
    let (script, router, at) = browser();
    script.stall_from("Page.captureScreenshot", 1);
    let target = target();
    let pending = capture(&router, &target, &Shot::FullPage, 1.0, &host_metrics);
    let dropped = tokio::time::timeout(Duration::from_secs(5), pending).await;
    assert!(dropped.is_err(), "the second shot never answers");
    // The guard's task runs on the runtime: wait for it, bounded.
    for _ in 0..1000 {
        if after_the_measure(&script).last().map(String::as_str) == Some("put back 120") {
            break;
        }
        tokio::task::yield_now().await;
    }
    let done = after_the_measure(&script);
    assert_eq!(
        done[done.len() - 3..],
        ["shot 800 800 false", "show", "put back 120"],
        "{done:?}"
    );
    assert_eq!(*lock(&at), 120.0);
}

#[tokio::test]
async fn a_windowed_mobile_view_measured_at_the_windows_ratio_is_stacked_at_its_own() {
    // RB-099-41, the agent acceptance with 0.9.9-pre.6: a grid view at `dpr` 3 whose layout
    // metrics measure 1.5 device px per CSS px (the window's, not the emulated 3). Its shots are
    // painted at 3: stacked at 1.5 the image was half the page, sections skipped and overlapping.
    let (script, router, _) = browser();
    let mobile = CaptureTarget {
        session: "S1".to_owned(),
        metrics: json!({ "width": 100, "height": 600, "deviceScaleFactor": 3.0, "mobile": true }),
        height: 800,
        dpr: 3.0,
        hidden: false,
    };
    script.answer(
        "Page.getLayoutMetrics",
        json!({
            "cssVisualViewport": { "pageX": 0.0, "pageY": 120.0, "clientHeight": 800.0 },
            "cssLayoutViewport": { "pageX": 0.0, "pageY": 120.0 },
            "cssContentSize": { "width": 100.0, "height": 2000.0 },
            "contentSize": { "width": 150.0, "height": 3000.0 }
        }),
    );
    let image = rb_visual::Rgba::new(300, 2400, [1, 2, 3, 255]).expect("small");
    let shot = rb_visual::encode_png(&image).expect("encoded");
    script.answer(
        "Page.captureScreenshot",
        json!({ "data": base64::engine::general_purpose::STANDARD.encode(shot) }),
    );
    let restore = || Some(mobile.metrics.clone());
    let png = capture(&router, &mobile, &Shot::FullPage, 1.0, &restore)
        .await
        .expect("captured");
    assert_eq!(
        rb_visual::png_size(&png),
        Some((300, 6000)),
        "2000 CSS px at 3"
    );
    assert_eq!(rb_visual::page_height(&png), Some(2000));
    assert_eq!(script.params("Page.captureScreenshot").len(), 3);
}

#[test]
fn the_scroll_top_is_read_from_a_step_script_only() {
    let step = crate::capture::lazy_script::step(
        Some(crate::capture::lazy::Scroll { x: 0.0, y: 852.0 }),
        1000,
    )
    .expect("a script");
    assert_eq!(top_of(&step), Some(852.0));
    assert_eq!(top_of("document.images"), None);
}
