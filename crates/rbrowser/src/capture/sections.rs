//! The full page's shots (`super::cdp`, RB-099-11, RB-099-41): its plan from the page measured at
//! the breakpoint's height, and its sections taken one after another and stacked into one PNG.
//!
//! The viewport stays the breakpoint's: one stretched to the page made every `vh` height grow
//! with it (RB-099-41). Each section is scrolled into view by the page's scripts (the sync
//! agent's echo marker set first, then two frames waited for, `super::lazy_script::step`) and
//! taken there (`captureBeyondViewport: false`), the last only the rows that are left at the
//! viewport's bottom. What an earlier capture left hidden is shown first; from the second section
//! on, after each scroll, the page's fixed and stuck sticky elements are hidden (and one back in
//! its place shown), so they show once, at the top; after the last - also when a shot failed -
//! they are put back exactly (`super::fixed_script`; a dropped capture: `super::cdp`'s guard). A
//! section the page did not scroll to, and every section of a page whose scripts do not run, is a
//! clip of the layout beyond the viewport (RB-099-11) - except in a windowless render view, which
//! paints only its own rectangle: its shot fails with [`NOT_SCROLLABLE`] rather than repeat the
//! top. The PNG names the page's height (`rb_visual::note::PAGE_HEIGHT_KEY`).

use std::sync::Arc;
use std::time::Duration;

use rb_engine::EngineError;
use serde_json::Value;
use tokio::time::timeout;

use super::cdp::{CaptureTarget, Clip, number, screenshot};
use super::full_page::{FullPagePlan, Section, Sections, device_ratio, painted_ratio, plan};
use super::lazy::{LazyPage, SHOT_MARKER_MS, Scroll, Seen};
use crate::cdp::CdpRouter;

/// The longest one script of the sections (a scroll, the hide, the show) may take.
pub(super) const SCRIPT_TIMEOUT: Duration = Duration::from_secs(2);
/// How far a section may lie outside the viewport by rounding, in CSS px.
const SLACK: f64 = 0.5;
/// The start of the error of a full page a windowless render view cannot scroll: a section
/// beyond its viewport would repeat the top of the page.
pub const NOT_SCROLLABLE: &str = "full_page.not_scrollable";

/// The plan of a full page `content` CSS px tall in the page `metrics` describe, seen through a
/// `viewport` CSS px tall.
pub(super) fn page_plan(
    metrics: &Value,
    content: f64,
    target: &CaptureTarget,
    viewport: f64,
    scale: f64,
    sections: Sections,
) -> Result<FullPagePlan, EngineError> {
    let width = number(&target.metrics, "/width")?;
    let ratio = device_ratio(metrics, target.dpr);
    plan(content, viewport, width, ratio, scale, sections).ok_or_else(|| {
        EngineError::Invalid(format!(
            "the view is too wide for a full-page shot at a pixel ratio of {ratio}"
        ))
    })
}

/// The height in CSS px the page shows of itself: its visual viewport's (`Page.getLayoutMetrics`),
/// at most the breakpoint's `nominal` height.
pub(super) fn in_view_height(metrics: &Value, nominal: f64) -> f64 {
    metrics
        .pointer("/cssVisualViewport/clientHeight")
        .and_then(Value::as_f64)
        .filter(|height| height.is_finite() && *height >= 1.0)
        .map_or(nominal, |height| height.min(nominal))
}

/// What every section of one full page shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    /// The view's width in CSS px.
    pub width: f64,
    /// The output scale.
    pub scale: f64,
    /// The height in CSS px the page shows of itself ([`in_view_height`]).
    pub viewport: f64,
    /// The view is a windowless render view: it paints only its own rectangle, so no section is
    /// taken beyond its viewport ([`NOT_SCROLLABLE`]).
    pub windowless: bool,
}

/// Whether `section` lies within what the page shows at `seen`, seen through `viewport` CSS px
/// (the lower of it and the page's own), within [`SLACK`] either way.
pub(super) fn shows(seen: &Seen, section: &Section, viewport: f64) -> bool {
    let bottom = seen.at.y + viewport.min(seen.viewport);
    seen.at.y <= section.y + SLACK && section.y + section.height <= bottom + SLACK
}

/// The sections of `plan` as one PNG: scrolled into view on `page` (none: each beyond the
/// viewport), what an earlier capture left hidden shown first, the fixed and stuck sticky
/// elements hidden after each scroll from the second section on and shown again after the last; a
/// single whole section as Chromium gave it, else stacked (and a cut recorded) on a blocking
/// thread. A first shot painted at another ratio than planned has the page planned again at its
/// ratio ([`painted_ratio`]). The PNG names the page's height.
pub(super) async fn full_page(
    cdp: &Arc<CdpRouter>,
    session: Option<&str>,
    plan: &FullPagePlan,
    frame: Frame,
    page: Option<&dyn LazyPage>,
) -> Result<Vec<u8>, EngineError> {
    if let Some(page) = page {
        show(page).await;
    }
    let mut plan = plan.clone();
    // Set before the hide runs: one that timed out may still have hidden them.
    let mut hidden = false;
    let shots = take(cdp, session, &mut plan, frame, page, &mut hidden).await;
    if let Some(page) = page.filter(|_| hidden) {
        show(page).await;
    }
    let png = stack(&plan, shots?).await?;
    Ok(rb_visual::note::with_page_height(&png, plan.page).unwrap_or(png))
}

/// One shot per section of `plan`, top to bottom; `plan` made again at the first shot's ratio
/// when it was painted at another.
async fn take(
    cdp: &Arc<CdpRouter>,
    session: Option<&str>,
    plan: &mut FullPagePlan,
    frame: Frame,
    page: Option<&dyn LazyPage>,
    hidden: &mut bool,
) -> Result<Vec<Vec<u8>>, EngineError> {
    let mut shots = Vec::with_capacity(plan.sections.len());
    let mut checked = false;
    while let Some(section) = plan.sections.get(shots.len()).cloned() {
        let index = shots.len();
        let left = match page {
            Some(page) => {
                let left = scroll_to(page, &section, frame.viewport).await;
                // After the scroll: a header its handler made fixed there is hidden as well.
                if index > 0 {
                    *hidden = true;
                    hide(page).await;
                }
                left
            }
            None => None,
        };
        if left.is_none() && frame.windowless {
            tracing::warn!(
                section = section.y,
                "a render view cannot scroll the page to a section; the full-page shot fails"
            );
            return Err(EngineError::Invalid(format!(
                "{NOT_SCROLLABLE}: the render view could not scroll the page to {} px, and a \
                 section beyond its viewport would repeat the top of the page",
                section.y
            )));
        }
        let clip = Clip {
            x: left.unwrap_or(0.0),
            y: section.y,
            width: frame.width,
            height: section.height,
            scale: frame.scale,
        };
        let png = screenshot(cdp, session, clip, left.is_none()).await?;
        if !checked {
            checked = true;
            if replanned(plan, &png, frame)? && !same_cut(plan, &section) {
                // The first section is cut otherwise at that ratio: taken again.
                continue;
            }
        }
        shots.push(png);
    }
    Ok(shots)
}

/// Makes `plan` again at the ratio `png` (the first shot) was painted at, when that is another
/// (RB-099-41: the measure before the shot can be the window's, not the view's); whether it did.
fn replanned(plan: &mut FullPagePlan, png: &[u8], frame: Frame) -> Result<bool, EngineError> {
    let Some((png_width, _)) = rb_visual::png_size(png) else {
        return Ok(false);
    };
    let Some(ratio) = painted_ratio(png_width, frame.width, frame.scale, plan.ratio) else {
        return Ok(false);
    };
    tracing::debug!(
        planned = plan.ratio,
        painted = ratio,
        "a full page's first shot was painted at another ratio; its sections are planned again"
    );
    *plan = plan.at_ratio(ratio).ok_or_else(|| {
        EngineError::Invalid(format!(
            "the view is too wide for a full-page shot at a pixel ratio of {ratio}"
        ))
    })?;
    Ok(true)
}

/// Whether `plan` starts with `section` (its top and height).
fn same_cut(plan: &FullPagePlan, section: &Section) -> bool {
    plan.sections
        .first()
        .is_some_and(|first| first.y == section.y && first.height == section.height)
}

/// Scrolls `page` to `section` and waits for its frames; the page's left when the section is
/// then in view, else `None` (it is taken beyond the viewport).
async fn scroll_to(page: &dyn LazyPage, section: &Section, viewport: f64) -> Option<f64> {
    let to = Scroll {
        x: 0.0,
        y: section.y,
    };
    match timeout(SCRIPT_TIMEOUT, page.step(Some(to), SHOT_MARKER_MS)).await {
        Ok(Ok(seen)) if shows(&seen, section, viewport) => Some(seen.at.x),
        Ok(Ok(seen)) => {
            tracing::debug!(
                at = seen.at.y,
                section = section.y,
                "the page did not scroll to a section; it is taken beyond the viewport"
            );
            None
        }
        Ok(Err(error)) => {
            tracing::debug!(%error, "a section was not scrolled into view");
            None
        }
        Err(_) => {
            tracing::debug!("a section was not scrolled into view in time");
            None
        }
    }
}

/// Hides what of `page` is fixed or stuck at its scroll, for the sections after the first.
async fn hide(page: &dyn LazyPage) {
    match timeout(SCRIPT_TIMEOUT, page.hide_fixed()).await {
        Ok(Ok(hidden)) => tracing::debug!(hidden, "fixed and sticky elements hidden"),
        Ok(Err(error)) => tracing::debug!(%error, "the fixed and sticky elements stay"),
        Err(_) => tracing::debug!("the fixed and sticky elements were not hidden in time"),
    }
}

/// Shows what the hide of `page` hid again, as it was.
async fn show(page: &dyn LazyPage) {
    match timeout(SCRIPT_TIMEOUT, page.show_fixed()).await {
        Ok(Ok(shown)) => tracing::debug!(shown, "fixed and sticky elements shown again"),
        Ok(Err(error)) => tracing::warn!(%error, "fixed and sticky elements were not shown again"),
        Err(_) => tracing::warn!("fixed and sticky elements were not shown again in time"),
    }
}

/// `shots` as one PNG: a single whole section as it is, else stacked on a blocking thread.
async fn stack(plan: &FullPagePlan, mut shots: Vec<Vec<u8>>) -> Result<Vec<u8>, EngineError> {
    if shots.len() == 1 && !plan.truncated {
        return shots
            .pop()
            .ok_or_else(|| EngineError::Invalid("no section was captured".to_owned()));
    }
    if plan.truncated {
        tracing::warn!(
            page = plan.page,
            captured = plan.height,
            "a full page is taller than an image may be; the screenshot is cut"
        );
    }
    let rows: Vec<u32> = plan.sections.iter().map(|section| section.rows).collect();
    let truncated = plan.truncated.then(|| rb_visual::Truncated {
        page_height: css_px(plan.page),
        captured_height: css_px(plan.height),
    });
    tokio::task::spawn_blocking(move || {
        let sections: Vec<rb_visual::stitch::Section<'_>> = shots
            .iter()
            .zip(rows)
            .map(|(png, rows)| rb_visual::stitch::Section {
                png: png.as_slice(),
                rows,
            })
            .collect();
        rb_visual::stitch(&sections, truncated)
    })
    .await
    .map_err(|error| EngineError::Invalid(format!("stitching the sections: {error}")))?
    .map_err(|error| EngineError::Invalid(format!("stitching the sections: {error}")))
}

/// A whole CSS height as `u32`.
fn css_px(height: f64) -> u32 {
    height.clamp(0.0, f64::from(u32::MAX)) as u32
}

#[cfg(test)]
#[path = "sections_tests.rs"]
mod tests;
