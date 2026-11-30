//! The full-page shots of a windowless render view (RB-090-88, RB-099-41): the view keeps its
//! breakpoint's size, the page is taken one viewport at a time, and a page the view cannot scroll
//! fails its shot rather than repeat the top.

use rb_engine::chromium::hidden::RenderBackend;
use serde_json::Value;

use super::fake::{Fixture, Scripted, Window, browser, browser_with, spec};
use crate::cdp::lock;

/// The methods sent from the last `Page.getLayoutMetrics` on, the window's resizes among them.
fn from_the_shot(scripted: &Scripted) -> Vec<(String, Value)> {
    let sent = lock(&scripted.sent).clone();
    let start = sent
        .iter()
        .rposition(|message| message["method"] == "Page.getLayoutMetrics")
        .expect("a shot");
    sent[start..]
        .iter()
        .filter(|message| message["method"] != "Runtime.evaluate")
        .map(|message| {
            let method = message["method"].as_str().unwrap_or_default().to_owned();
            let height = message["params"]["height"].clone();
            (method, height)
        })
        .collect()
}

#[tokio::test]
async fn a_full_page_shot_keeps_the_windowless_view_at_the_breakpoints_size() {
    // RB-099-41: a viewport stretched to the page made every `vh` height grow with it. The view
    // keeps its size and the emulation its height; the page is taken one viewport at a time.
    let Fixture {
        scripted,
        window,
        backend,
        ..
    } = browser();
    let view = backend.open(&spec("default")).await.expect("opens");
    backend
        .navigate(view, "http://127.0.0.1:9/long")
        .await
        .expect("loads");
    let png = backend.screenshot(view, true).await.expect("captures");
    assert_eq!(rb_visual::png_size(&png), Some((1, 4000)));
    let order = from_the_shot(&scripted);
    let shot = ("Page.captureScreenshot".to_owned(), Value::Null);
    let expected: Vec<(String, Value)> = vec![
        ("Page.getLayoutMetrics".to_owned(), Value::Null),
        shot.clone(),
        shot.clone(),
        shot,
    ];
    assert_eq!(order, expected);
    assert!(lock(&window.resized).is_empty());
}

#[tokio::test]
async fn a_page_the_windowless_view_cannot_scroll_fails_its_full_page_shot() {
    // Code review, wave 099-w45: a windowless view paints only its own rectangle - a clip beyond
    // it repeated the top of the page. The shot fails with its reason, into run.json.
    let Fixture {
        scripted, backend, ..
    } = browser_with(
        Scripted {
            static_page: true,
            ..Scripted::default()
        },
        Window::default(),
    );
    let view = backend.open(&spec("default")).await.expect("opens");
    let error = backend
        .screenshot(view, true)
        .await
        .expect_err("not scrollable");
    assert!(
        error
            .to_string()
            .contains(crate::capture::cdp::NOT_SCROLLABLE),
        "{error}"
    );
    assert!(scripted.sent("Page.captureScreenshot").is_empty());
}

#[tokio::test]
async fn a_viewport_shot_keeps_the_windowless_views_size() {
    let Fixture {
        window, backend, ..
    } = browser();
    let view = backend.open(&spec("default")).await.expect("opens");
    backend.screenshot(view, false).await.expect("captures");
    assert!(lock(&window.resized).is_empty());
}
