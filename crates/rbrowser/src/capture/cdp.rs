//! One capture of one Chromium view over its flat CDP session (ADR 0001): never a read of the
//! screen. rBrowser owns `Emulation.setDeviceMetricsOverride`, so a capture that needs another
//! viewport height (the breakpoint's own height instead of the cell's) sets it for the capture
//! only and then sends the host's metrics again - also when the capture failed.
//!
//! - `viewport`: the visual viewport at the breakpoint's size, `clip` from
//!   `Page.getLayoutMetrics` (a clip renders at the emulated DPR, not at the cell's scale).
//! - `fullPage`: the page as [`super::full_page::plan`] cuts it, at the breakpoint's height
//!   (RB-099-41): before it the lazy-loading pre-pass walks the page so its lazy images load and
//!   lets it settle ([`super::lazy`], RB-099-28, RB-099-31); the page is measured after it, each
//!   section scrolled into view and taken there, the fixed and sticky elements only in the first,
//!   and stacked into one PNG by `rb_visual::stitch` off the runtime's threads (RB-099-11,
//!   [`super::sections`]); the view is scrolled back to where it was once the metrics are the
//!   host's again. The viewport is never taller than the breakpoint's: stretched to the page, it
//!   made every `vh` height grow with it.
//! - `element`: `DOM.querySelector` (or a picked node), `DOM.getBoxModel`'s border box plus
//!   the padding, moved into the page by the scroll offset, `captureBeyondViewport`, so an
//!   element out of the viewport is captured as well ([`super::element`]).
//!
//! No shot shows a scrollbar (RB-099-35): a desktop view's are hidden for the capture and shown
//! again afterwards ([`super::scrollbars`]); a mobile view has hidden them already.

use std::sync::Arc;

use base64::Engine as _;
use rb_engine::EngineError;
use serde_json::{Value, json};

use super::element::{element, query};
use super::full_page::Sections;
use super::lazy::{self, LazyPage, Prepass, put_back};
use super::page_guard::PutBackOnDrop;
use super::scrollbars;
use super::sections::{Frame, full_page, in_view_height, page_plan};
use crate::cdp::CdpRouter;

pub use super::element::element_clip;
pub use super::full_page::MAX_DEVICE_PX;
pub use super::sections::NOT_SCROLLABLE;
/// The longest selector taken.
pub const MAX_SELECTOR_LEN: usize = 1024;

/// What a capture needs of a view, from the host (`Host::capture_target`).
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureTarget {
    /// The view's flat CDP session.
    pub session: String,
    /// The parameters of `Emulation.setDeviceMetricsOverride` the host sent last.
    pub metrics: Value,
    /// The breakpoint's viewport height in CSS px (`0`: the cell's).
    pub height: u32,
    /// The device pixel ratio (`0`: the display's own).
    pub dpr: f64,
    /// The view is hidden (out of sight) and throttled.
    pub hidden: bool,
}

/// Which part of the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Shot {
    /// The viewport at the breakpoint's size.
    Viewport,
    /// The whole page.
    FullPage,
    /// One element, found by `selector`, with `padding` CSS px around it.
    Element {
        /// A CSS selector.
        selector: String,
        /// CSS px around the element.
        padding: u32,
    },
    /// One element the user picked (`Overlay.inspectNodeRequested`).
    Picked {
        /// The node.
        backend_node_id: i64,
        /// CSS px around the element.
        padding: u32,
    },
}

/// The `clip` of `Page.captureScreenshot`, in CSS px of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
    /// The scale of the output (`1`: the emulated DPR; `1 / dpr`: CSS px).
    pub scale: f64,
}

impl Clip {
    fn to_json(self) -> Value {
        json!({
            "x": self.x,
            "y": self.y,
            "width": self.width,
            "height": self.height,
            "scale": self.scale,
        })
    }
}

/// `params` with another `height`.
pub(super) fn with_height(params: &Value, height: f64) -> Value {
    let mut params = params.clone();
    if let Some(object) = params.as_object_mut() {
        object.insert("height".to_owned(), json!(height));
    }
    params
}

pub(super) fn number(value: &Value, pointer: &str) -> Result<f64, EngineError> {
    value
        .pointer(pointer)
        .and_then(Value::as_f64)
        .ok_or_else(|| EngineError::Invalid(format!("CDP answered without {pointer}")))
}

/// Captures `shot` of the view behind `target` as PNG bytes at `scale`. `restore` gives the
/// metrics to send back afterwards (the host's at that moment; `None`: the view is gone). A full
/// page's lazy-loading pre-pass runs in rBrowser's capture world.
pub async fn capture(
    cdp: &Arc<CdpRouter>,
    target: &CaptureTarget,
    shot: &Shot,
    scale: f64,
    restore: &(dyn Fn() -> Option<Value> + Send + Sync),
) -> Result<Vec<u8>, EngineError> {
    capture_in(cdp, target, shot, scale, restore, None).await
}

/// [`capture`] whose full-page pre-pass (RB-099-28) and section scrolls (RB-099-41) run in
/// `agent`, the sync agent's world of the view (its session and context), so the agent captures
/// none of its scrolls; `None`: rBrowser's capture world (a view without an agent has nothing to
/// echo).
pub async fn capture_in(
    cdp: &Arc<CdpRouter>,
    target: &CaptureTarget,
    shot: &Shot,
    scale: f64,
    restore: &(dyn Fn() -> Option<Value> + Send + Sync),
    agent: Option<(String, i64)>,
) -> Result<Vec<u8>, EngineError> {
    capture_with(cdp, target, shot, scale, restore, agent, false).await
}

/// [`capture`] of a windowless render view (the sitemap's, RB-090-83): it paints only its own
/// rectangle, so a full page whose section it cannot scroll into view fails with
/// [`NOT_SCROLLABLE`] instead of repeating the top of the page (RB-099-41).
pub async fn capture_windowless(
    cdp: &Arc<CdpRouter>,
    target: &CaptureTarget,
    shot: &Shot,
    scale: f64,
    restore: &(dyn Fn() -> Option<Value> + Send + Sync),
) -> Result<Vec<u8>, EngineError> {
    capture_with(cdp, target, shot, scale, restore, None, true).await
}

async fn capture_with(
    cdp: &Arc<CdpRouter>,
    target: &CaptureTarget,
    shot: &Shot,
    scale: f64,
    restore: &(dyn Fn() -> Option<Value> + Send + Sync),
    agent: Option<(String, i64)>,
    windowless: bool,
) -> Result<Vec<u8>, EngineError> {
    let session = Some(target.session.as_str());
    let current = number(&target.metrics, "/height")?;
    let nominal_height = if target.height > 0 {
        f64::from(target.height)
    } else {
        current
    };
    // No screenshot shows a scrollbar (RB-099-35): a desktop view's are hidden before the page
    // is walked or measured; a mobile view has none.
    let unhide = scrollbars::shown(&target.metrics);
    if unhide {
        scrollbars::set(cdp, &target.session, true).await;
    }
    // The breakpoint's own height instead of the cell's - the only override, a full page's too
    // (RB-099-41). Set before the call: one that failed may still have taken effect.
    let overridden = (nominal_height - current).abs() > f64::EPSILON;
    let mut result = Ok(());
    if overridden {
        result = cdp
            .call(
                "Emulation.setDeviceMetricsOverride",
                with_height(&target.metrics, nominal_height),
                session,
            )
            .await
            .map(|_| ());
    }
    // The pre-pass walks the page at the breakpoint's height, before the page is measured.
    let (page, walked) = match (&result, shot) {
        (Ok(()), Shot::FullPage) => lazy::run(cdp, &target.session, agent).await,
        _ => (None, Prepass::default()),
    };
    // A capture dropped from here on still shows the hidden elements and scrolls the page back.
    let mut guard = page
        .clone()
        .zip(walked.start)
        .map(|(page, start)| PutBackOnDrop::new(page, start));
    // Only a page the pre-pass could scroll has its sections scrolled into view.
    let scrolled = page
        .as_ref()
        .filter(|_| walked.start.is_some())
        .map(|page| page as &dyn LazyPage);
    let result = match result {
        Ok(()) => shoot(
            cdp,
            target,
            shot,
            scale,
            nominal_height,
            scrolled,
            windowless,
        )
        .await
        .map(|png| walked.mark(png)),
        Err(error) => Err(error),
    };
    // Back to the host's metrics whatever happened; a failed restore wins over the image (the
    // caller then has the host send everything again).
    let host = restore();
    let restored = match host.clone().filter(|_| overridden) {
        Some(params) => cdp
            .call("Emulation.setDeviceMetricsOverride", params, session)
            .await
            .map(|_| ()),
        None => Ok(()),
    };
    // The scrollbars as the view's breakpoint has them now; a view gone gets nothing.
    if unhide && host.as_ref().is_some_and(scrollbars::shown) {
        scrollbars::set(cdp, &target.session, false).await;
    }
    if let (Some(page), Some(start)) = (&page, walked.start) {
        put_back(page, start).await;
    }
    if let Some(guard) = guard.as_mut() {
        guard.disarm();
    }
    restored.and(result)
}

/// `shot` of the view at the breakpoint's height; a full page scrolled section by section on
/// `page` (none: each section beyond the viewport, which a `windowless` view refuses).
async fn shoot(
    cdp: &Arc<CdpRouter>,
    target: &CaptureTarget,
    shot: &Shot,
    scale: f64,
    nominal_height: f64,
    page: Option<&dyn LazyPage>,
    windowless: bool,
) -> Result<Vec<u8>, EngineError> {
    let session = Some(target.session.as_str());
    let width = number(&target.metrics, "/width")?;
    let metrics = cdp
        .call("Page.getLayoutMetrics", json!({}), session)
        .await?;
    let (clip, beyond) = match shot {
        Shot::Viewport => {
            let clip = Clip {
                x: number(&metrics, "/cssVisualViewport/pageX")?,
                y: number(&metrics, "/cssVisualViewport/pageY")?,
                width,
                height: nominal_height,
                scale,
            };
            (clip, false)
        }
        Shot::FullPage => {
            // Measured once, at the breakpoint's height, after the pre-pass settled the page: a
            // page that grows while it is taken is cut at this height (RB-099-41).
            let content = number(&metrics, "/cssContentSize/height")?;
            let viewport = in_view_height(&metrics, nominal_height);
            let sections = if page.is_some() {
                Sections::Scrolled
            } else {
                Sections::Beyond
            };
            let plan = page_plan(&metrics, content, target, viewport, scale, sections)?;
            let frame = Frame {
                width,
                scale,
                viewport,
                windowless,
            };
            return full_page(cdp, session, &plan, frame, page).await;
        }
        Shot::Element { selector, padding } => {
            let node = query(cdp, session, selector).await?;
            let model = cdp
                .call("DOM.getBoxModel", json!({ "nodeId": node }), session)
                .await?;
            (element(&metrics, &model, *padding, scale)?, true)
        }
        Shot::Picked {
            backend_node_id,
            padding,
        } => {
            let model = cdp
                .call(
                    "DOM.getBoxModel",
                    json!({ "backendNodeId": backend_node_id }),
                    session,
                )
                .await?;
            (element(&metrics, &model, *padding, scale)?, true)
        }
    };
    screenshot(cdp, session, clip, beyond).await
}

/// One `Page.captureScreenshot` of `clip` as PNG bytes.
pub(super) async fn screenshot(
    cdp: &Arc<CdpRouter>,
    session: Option<&str>,
    clip: Clip,
    beyond: bool,
) -> Result<Vec<u8>, EngineError> {
    let answer = cdp
        .call(
            "Page.captureScreenshot",
            json!({
                "format": "png",
                "clip": clip.to_json(),
                "captureBeyondViewport": beyond,
                "fromSurface": true,
            }),
            session,
        )
        .await?;
    let data = answer
        .get("data")
        .and_then(Value::as_str)
        .ok_or_else(|| EngineError::Invalid("captureScreenshot gave no data".to_owned()))?;
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|error| EngineError::Invalid(format!("captureScreenshot data: {error}")))
}

#[cfg(test)]
#[path = "cdp_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "full_page_capture_tests.rs"]
mod full_page_tests;
