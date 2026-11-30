//! The page scripts of the lazy-loading pre-pass (RB-099-28, [`super::lazy`]). Both run in an
//! isolated world - the sync agent's or rBrowser's capture world - so the page neither sees nor
//! can stop them; every value in them is a number or JSON.
//!
//! - [`step`]: sets the sync agent's echo marker (`replay { ms }`; nothing the scroll causes is
//!   captured and sent to the other views), scrolls the document instantly to a position, waits
//!   for two animation frames (an `IntersectionObserver` reports after the frame that moved the
//!   page; [`FRAME_GIVE_UP_MS`] when the page paints none), and answers where the page is. It
//!   also scrolls each section of a full page into view for its shot (`super::sections`,
//!   RB-099-41).
//! - [`settle`] (RB-099-31): within the given time waits for a quiet page (a reveal shown
//!   again on the way back, a script's tween; [`QUIET_MS`], at most [`MAX_QUIET_MS`]), puts the
//!   finite animations of the document timeline at their final look (one run again on the way
//!   back or held at its start by the capture's freeze showed nothing above the fold), then
//!   waits until every image and CSS background image still loading across the viewport's
//!   width is decoded (a broken one counts as done; a `<picture>` or `srcset` source chosen
//!   anew counts as loading), and answers how many still are. It runs after the way back
//!   (`super::lazy::settle_again`).

use std::time::Duration;

use rb_engine::EngineError;
use rb_sync::{AGENT_GLOBAL, AgentCommand};
use serde_json::Value;

use super::lazy::{Scroll, Seen};

/// The longest wait for the two frames after a scroll, in ms: a page out of sight paints none.
pub const FRAME_GIVE_UP_MS: u32 = 100;
/// The settle waits until the page changed no style, class or child for this long, in ms: a
/// scroll handler throttled to 100 ms has shown what came back into view by then.
pub const QUIET_MS: u32 = 150;
/// The longest wait for a quiet page, in ms: one that never stops (a ticker) waits no longer.
pub const MAX_QUIET_MS: u32 = 1000;
/// The most elements whose background image the settle reads.
pub const MAX_ELEMENTS: u32 = 5000;
/// The most background images the settle waits for.
pub const MAX_BACKGROUNDS: u32 = 100;

/// The settle script's function (RB-099-31).
const SETTLE: &str = include_str!("lazy_settle.js");

/// `value` when finite, else 0.
fn finite(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

/// The step script: the echo marker for `marker_ms`, the scroll to `to` (none: only read), and
/// the answer `{x, y, height, viewport}` in CSS px.
pub fn step(to: Option<Scroll>, marker_ms: u32) -> Result<String, EngineError> {
    let marker = serde_json::to_string(&AgentCommand::Replay { ms: marker_ms })
        .map_err(|error| EngineError::Invalid(error.to_string()))?;
    let scroll = match to {
        Some(to) => format!(
            "window.scrollTo({{left:{},top:{},behavior:'instant'}});await frames();",
            finite(to.x),
            finite(to.y)
        ),
        None => String::new(),
    };
    Ok(format!(
        "(async()=>{{const agent=globalThis.{AGENT_GLOBAL};if(agent)agent.command({marker});\
         const frames=()=>new Promise((done)=>{{const late=setTimeout(done,{FRAME_GIVE_UP_MS});\
         requestAnimationFrame(()=>requestAnimationFrame(()=>{{clearTimeout(late);done();}}));}});\
         {scroll}const root=document.scrollingElement||document.documentElement;\
         return{{x:window.scrollX,y:window.scrollY,height:root.scrollHeight,\
         viewport:window.innerHeight}};}})()"
    ))
}

/// The settle script: within `wait` the page goes quiet, its finite animations go to their
/// final look and the images and background images still loading are waited for
/// (`lazy_settle.js`); answers `{pending}`.
pub fn settle(wait: Duration) -> String {
    let ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
    format!(
        "({}\n)({ms},{QUIET_MS},{MAX_QUIET_MS},{MAX_ELEMENTS},{MAX_BACKGROUNDS})",
        SETTLE.trim_end()
    )
}

/// The answer of [`step`]; `None` for anything else (no viewport, a value not finite).
pub fn seen(value: &Value) -> Option<Seen> {
    let number = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_f64)
            .filter(|number| number.is_finite())
    };
    let viewport = number("viewport").filter(|viewport| *viewport >= 1.0)?;
    Some(Seen {
        at: Scroll {
            x: number("x")?,
            y: number("y")?,
        },
        height: number("height")?.max(0.0),
        viewport,
    })
}

/// The answer of [`images`]: the images still loading.
pub fn pending(value: &Value) -> Option<u32> {
    let pending = value.get("pending")?.as_u64()?;
    Some(u32::try_from(pending).unwrap_or(u32::MAX))
}

#[cfg(test)]
#[path = "lazy_script_tests.rs"]
mod tests;
