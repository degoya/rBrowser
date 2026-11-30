//! Screenshots without scrollbars (RB-099-35, the owner's decision of 2026-11-27): a desktop
//! view keeps the classic scrollbars of a desktop browser, but no screenshot of any view shows
//! one. A mobile or narrow view has hidden them already
//! (`crate::emulation::cdp::scrollbars_hidden`); a capture of a desktop view hides them for its
//! time ([`shown`]: `Emulation.setScrollbarsHidden` before the page is measured, so the shots and
//! the full page's plan see the layout without them) and sets them back as the view's breakpoint
//! has them by then (`crate::capture::cdp::capture_in`). A browser that refuses the call costs no
//! screenshot.

use serde_json::Value;

use crate::cdp::CdpRouter;
use crate::emulation::cdp::{scrollbars_call, scrollbars_hidden_for};

/// Whether the view behind `metrics` (the `Emulation.setDeviceMetricsOverride` parameters the
/// host sent it) shows scrollbars: a desktop view (`mobile` false or absent, at least
/// `SCROLLBARS_SHOWN_FROM_PX` wide; no width: wide).
pub fn shown(metrics: &Value) -> bool {
    let mobile = metrics
        .get("mobile")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let width = metrics
        .get("width")
        .and_then(Value::as_u64)
        .map_or(u32::MAX, |width| u32::try_from(width).unwrap_or(u32::MAX));
    !scrollbars_hidden_for(mobile, width)
}

/// Hides (`hidden`) or shows the scrollbars of the view on `session`; a refusal is logged.
pub async fn set(cdp: &CdpRouter, session: &str, hidden: bool) {
    let call = scrollbars_call(hidden);
    if let Err(error) = cdp.call(call.method, call.params, Some(session)).await {
        tracing::warn!(%error, hidden, "the view's scrollbars were not set for the capture");
    }
}

#[cfg(test)]
#[path = "scrollbars_tests.rs"]
mod tests;
