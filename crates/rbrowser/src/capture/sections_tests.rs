//! The sections of a full page at the breakpoint's height (RB-099-41): scrolled into view in
//! order, what an earlier capture left shown first, the fixed and stuck sticky elements hidden
//! after each scroll from the second on and put back after the last; a windowless view refuses a
//! section beyond its viewport.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use serde_json::json;

use super::*;
use crate::capture::full_page::{Sections, plan};
use crate::capture::lazy::{SHOT_MARKER_MS, Scroll};
use crate::capture::scripted::Scripted;
use crate::cdp::lock;

/// What the sections asked of the page.
#[derive(Clone, Debug, PartialEq)]
enum Call {
    Step(f64, u32),
    Hide,
    Show,
}

/// A page `height` CSS px tall in a `viewport` that scrolls as far as it can (or, `frozen`, not
/// at all); each call recorded with the shots taken by then.
struct Page {
    script: Arc<Scripted>,
    viewport: f64,
    height: f64,
    at: Mutex<f64>,
    frozen: bool,
    calls: Mutex<Vec<(Call, usize)>>,
}

impl Page {
    fn new(script: &Arc<Scripted>, viewport: f64, height: f64) -> Self {
        Self {
            script: script.clone(),
            viewport,
            height,
            at: Mutex::new(300.0),
            frozen: false,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn record(&self, call: Call) {
        let shots = self.script.params("Page.captureScreenshot").len();
        lock(&self.calls).push((call, shots));
    }

    fn calls(&self) -> Vec<(Call, usize)> {
        lock(&self.calls).clone()
    }
}

#[async_trait]
impl LazyPage for Page {
    async fn step(&self, to: Option<Scroll>, marker_ms: u32) -> Result<Seen, EngineError> {
        let y = to.map_or(f64::NAN, |to| to.y);
        self.record(Call::Step(y, marker_ms));
        if let Some(to) = to.filter(|_| !self.frozen) {
            *lock(&self.at) = to.y.clamp(0.0, (self.height - self.viewport).max(0.0));
        }
        Ok(Seen {
            at: Scroll {
                x: 0.0,
                y: *lock(&self.at),
            },
            height: self.height,
            viewport: self.viewport,
        })
    }

    async fn settle(&self, _wait: Duration) -> Result<u32, EngineError> {
        Ok(0)
    }

    async fn hide_fixed(&self) -> Result<u32, EngineError> {
        self.record(Call::Hide);
        Ok(1)
    }

    async fn show_fixed(&self) -> Result<u32, EngineError> {
        self.record(Call::Show);
        Ok(1)
    }
}

/// A shot's answer: a PNG 1 px wide and `rows` rows tall.
fn png(rows: u32) -> Value {
    let image = rb_visual::Rgba::new(1, rows, [1, 2, 3, 255]).expect("small");
    let png = rb_visual::encode_png(&image).expect("encoded");
    json!({ "data": base64::engine::general_purpose::STANDARD.encode(png) })
}

/// `(x, y, height, captureBeyondViewport)` of every shot.
fn clips(script: &Scripted) -> Vec<(f64, f64, f64, bool)> {
    script
        .params("Page.captureScreenshot")
        .iter()
        .map(|shot| {
            let of = |key: &str| shot["clip"][key].as_f64().unwrap_or(-1.0);
            let beyond = shot["captureBeyondViewport"].as_bool().unwrap_or(true);
            (of("x"), of("y"), of("height"), beyond)
        })
        .collect()
}

/// A mobile view 393 CSS px wide at a ratio of 1, its viewport 852 CSS px tall.
fn frame() -> Frame {
    Frame {
        width: 393.0,
        scale: 1.0,
        viewport: 852.0,
        windowless: false,
    }
}

fn scrolled(content: f64) -> FullPagePlan {
    plan(content, 852.0, 393.0, 1.0, 1.0, Sections::Scrolled).expect("a plan")
}

#[tokio::test]
async fn each_section_is_scrolled_into_view_and_taken_there_in_order() {
    let (script, router) = Scripted::connect();
    script.answer("Page.captureScreenshot", png(852));
    let page = Page::new(&script, 852.0, 2000.0);
    let png = full_page(&router, Some("S1"), &scrolled(2000.0), frame(), Some(&page))
        .await
        .expect("captured");
    // The viewport's clip at each offset; the last only the 296 rows left, at the viewport's
    // bottom: the page stops at 1148.
    assert_eq!(
        clips(&script),
        [
            (0.0, 0.0, 852.0, false),
            (0.0, 852.0, 852.0, false),
            (0.0, 1704.0, 296.0, false)
        ]
    );
    assert_eq!(*lock(&page.at), 1148.0);
    // What an earlier capture left shown first; each scroll before its shot, with the marker
    // that holds over it; from the second on the fixed elements hidden after the scroll (one a
    // scroll handler made fixed too), and all shown again after the last.
    assert_eq!(
        page.calls(),
        [
            (Call::Show, 0),
            (Call::Step(0.0, SHOT_MARKER_MS), 0),
            (Call::Step(852.0, SHOT_MARKER_MS), 1),
            (Call::Hide, 1),
            (Call::Step(1704.0, SHOT_MARKER_MS), 2),
            (Call::Hide, 2),
            (Call::Show, 3),
        ]
    );
    assert_eq!(rb_visual::png_size(&png), Some((1, 2000)));
    assert_eq!(rb_visual::page_height(&png), Some(2000));
    assert_eq!(rb_visual::truncation(&png), None);
}

#[tokio::test]
async fn a_failed_shot_still_shows_the_fixed_elements_again() {
    let (script, router) = Scripted::connect();
    let shots = AtomicUsize::new(0);
    let answer = png(852);
    script.answer_with("Page.captureScreenshot", move |_| {
        if shots.fetch_add(1, Ordering::SeqCst) == 1 {
            Err("boom".to_owned())
        } else {
            Ok(answer.clone())
        }
    });
    let page = Page::new(&script, 852.0, 2000.0);
    let error = full_page(&router, Some("S1"), &scrolled(2000.0), frame(), Some(&page))
        .await
        .expect_err("the second shot fails");
    assert!(error.to_string().contains("boom"), "{error}");
    let calls: Vec<Call> = page.calls().into_iter().map(|(call, _)| call).collect();
    assert_eq!(
        calls,
        [
            Call::Show,
            Call::Step(0.0, SHOT_MARKER_MS),
            Call::Step(852.0, SHOT_MARKER_MS),
            Call::Hide,
            Call::Show,
        ]
    );
}

#[tokio::test]
async fn a_section_the_page_did_not_scroll_to_is_taken_beyond_the_viewport() {
    let (script, router) = Scripted::connect();
    script.answer("Page.captureScreenshot", png(852));
    let mut page = Page::new(&script, 852.0, 2000.0);
    page.frozen = true;
    *lock(&page.at) = 0.0;
    full_page(&router, Some("S1"), &scrolled(2000.0), frame(), Some(&page))
        .await
        .expect("captured");
    assert_eq!(
        clips(&script),
        [
            (0.0, 0.0, 852.0, false),
            (0.0, 852.0, 852.0, true),
            (0.0, 1704.0, 296.0, true)
        ]
    );
    assert_eq!(page.calls().last().map(|call| &call.0), Some(&Call::Show));
}

#[tokio::test]
async fn without_a_page_to_scroll_the_page_is_one_clip_beyond_the_viewport() {
    let (script, router) = Scripted::connect();
    script.answer("Page.captureScreenshot", png(2000));
    let plan = plan(2000.0, 852.0, 393.0, 1.0, 1.0, Sections::Beyond).expect("a plan");
    let png = full_page(&router, Some("S1"), &plan, frame(), None)
        .await
        .expect("captured");
    assert_eq!(clips(&script), [(0.0, 0.0, 2000.0, true)]);
    assert_eq!(rb_visual::png_size(&png), Some((1, 2000)));
    assert_eq!(rb_visual::page_height(&png), Some(2000));
}

#[test]
fn a_section_shows_when_it_lies_within_the_viewport_at_the_pages_position() {
    let seen = |y: f64| Seen {
        at: Scroll { x: 0.0, y },
        height: 2000.0,
        viewport: 852.0,
    };
    let section = |y: f64, height: f64| Section { y, height, rows: 0 };
    assert!(shows(&seen(0.0), &section(0.0, 852.0), 852.0));
    assert!(shows(&seen(1148.0), &section(1704.0, 296.0), 852.0));
    // Half a CSS px of rounding either way.
    assert!(shows(&seen(852.4), &section(852.0, 852.0), 852.0));
    assert!(!shows(&seen(853.0), &section(852.0, 852.0), 852.0));
    assert!(!shows(&seen(300.0), &section(852.0, 852.0), 852.0));
    // The lower of the page's viewport and the plan's counts.
    assert!(!shows(&seen(0.0), &section(0.0, 852.0), 800.0));
}

#[tokio::test]
async fn a_fractional_page_height_is_in_view_to_its_end_at_ratios_1_and_2_625() {
    // Code review, wave 099-w45: a last section rounded up past the page's end fell back beyond
    // the viewport, where `vh` grows again.
    for (ratio, rows) in [(1.0, 852), (2.625, 2226)] {
        let (script, router) = Scripted::connect();
        script.answer("Page.captureScreenshot", png(rows));
        let page = Page::new(&script, 852.0, 2000.4);
        let plan = plan(2000.4, 852.0, 393.0, ratio, 1.0, Sections::Scrolled).expect("a plan");
        let png = full_page(&router, Some("S1"), &plan, frame(), Some(&page))
            .await
            .expect("captured");
        let taken = clips(&script);
        assert!(
            taken.iter().all(|clip| !clip.3),
            "ratio {ratio}: every section in view: {taken:?}"
        );
        let end = taken.last().map(|clip| clip.1 + clip.2);
        assert_eq!(end, Some(2000.0), "ratio {ratio}");
        let height = (2000.0 * ratio) as u32;
        assert_eq!(
            rb_visual::png_size(&png),
            Some((1, height)),
            "ratio {ratio}"
        );
    }
}

#[tokio::test]
async fn a_windowless_view_refuses_a_section_it_cannot_scroll_to() {
    // Code review, wave 099-w45: a windowless render view paints only its own rectangle - a clip
    // beyond it repeated the top of the page.
    let windowless = Frame {
        windowless: true,
        ..frame()
    };
    let (script, router) = Scripted::connect();
    script.answer("Page.captureScreenshot", png(852));
    let mut page = Page::new(&script, 852.0, 2000.0);
    page.frozen = true;
    *lock(&page.at) = 0.0;
    let error = full_page(
        &router,
        Some("S1"),
        &scrolled(2000.0),
        windowless,
        Some(&page),
    )
    .await
    .expect_err("the page does not scroll");
    assert!(error.to_string().contains(NOT_SCROLLABLE), "{error}");
    assert_eq!(clips(&script), [(0.0, 0.0, 852.0, false)], "only the top");
    assert_eq!(page.calls().last().map(|call| &call.0), Some(&Call::Show));
    // A page whose scripts do not run at all: nothing is taken.
    let (script, router) = Scripted::connect();
    let plan = plan(2000.0, 852.0, 393.0, 1.0, 1.0, Sections::Beyond).expect("a plan");
    let error = full_page(&router, Some("S1"), &plan, windowless, None)
        .await
        .expect_err("no page to scroll");
    assert!(error.to_string().contains(NOT_SCROLLABLE), "{error}");
    assert!(script.params("Page.captureScreenshot").is_empty());
}

/// A shot's answer: a PNG `width` px wide and `rows` rows tall.
fn wide_png(width: u32, rows: u32) -> Value {
    let image = rb_visual::Rgba::new(width, rows, [1, 2, 3, 255]).expect("small");
    let png = rb_visual::encode_png(&image).expect("encoded");
    json!({ "data": base64::engine::general_purpose::STANDARD.encode(png) })
}

#[tokio::test]
async fn sections_painted_at_another_ratio_than_measured_are_stacked_at_theirs() {
    // RB-099-41, the agent acceptance with 0.9.9-pre.6: the grid's mobile view (`dpr` 3) measured
    // the window's 1.5; each section's shot had twice the rows its plan took, so the image was
    // half the page, with lazy 7 missing and others overlapping.
    let (script, router) = Scripted::connect();
    script.answer("Page.captureScreenshot", wide_png(300, 852 * 3));
    let page = Page::new(&script, 852.0, 2000.0);
    let measured = plan(2000.0, 852.0, 100.0, 1.5, 1.0, Sections::Scrolled).expect("a plan");
    let narrow = Frame {
        width: 100.0,
        ..frame()
    };
    let png = full_page(&router, Some("S1"), &measured, narrow, Some(&page))
        .await
        .expect("captured");
    assert_eq!(
        rb_visual::png_size(&png),
        Some((300, 6000)),
        "the whole page at 3"
    );
    // The same cuts at 3: the first shot is kept.
    assert_eq!(
        clips(&script),
        [
            (0.0, 0.0, 852.0, false),
            (0.0, 852.0, 852.0, false),
            (0.0, 1704.0, 296.0, false)
        ]
    );
}

#[tokio::test]
async fn a_first_section_cut_otherwise_at_the_painted_ratio_is_taken_again() {
    // A viewport of 853: whole rows at 1.5 need 852, at 3 the section is all 853.
    let (script, router) = Scripted::connect();
    script.answer("Page.captureScreenshot", wide_png(300, 853 * 3));
    let page = Page::new(&script, 853.0, 2000.0);
    let measured = plan(2000.0, 853.0, 100.0, 1.5, 1.0, Sections::Scrolled).expect("a plan");
    let narrow = Frame {
        width: 100.0,
        viewport: 853.0,
        ..frame()
    };
    let png = full_page(&router, Some("S1"), &measured, narrow, Some(&page))
        .await
        .expect("captured");
    assert_eq!(rb_visual::png_size(&png), Some((300, 6000)));
    assert_eq!(
        clips(&script),
        [
            (0.0, 0.0, 852.0, false),
            (0.0, 0.0, 853.0, false),
            (0.0, 853.0, 853.0, false),
            (0.0, 1706.0, 294.0, false)
        ]
    );
}
