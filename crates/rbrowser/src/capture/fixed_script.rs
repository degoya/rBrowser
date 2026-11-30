//! The page scripts that show a full page's fixed and sticky elements once (RB-099-41): a page
//! taken one viewport at a time would show a fixed header (or a stuck sticky one, a cookie bar,
//! a floating button) in every section. From the second section on, [`hide`] runs after each
//! scroll (`fixed_hide.js`): it hides what is fixed or stuck now - also a header a scroll handler
//! made fixed - and gives back what is in its place again; [`show`] (`fixed_show.js`) puts back
//! exactly the inline `visibility` and transition values it changed, after the last section -
//! also after a failed or dropped shot - and before the first (what an earlier capture left).
//! Both run in the same isolated world as the lazy-loading pre-pass (`super::lazy`), so the page
//! neither sees nor can stop them; `visibility` changes no layout, so the page keeps its height.

use serde_json::Value;

/// The global of the isolated world that keeps what [`hide`] changed until [`show`].
pub const KEPT: &str = "__rbCaptureFixed";
/// The most elements (the document's and its open shadow roots') whose position the hide reads.
pub const MAX_ELEMENTS: u32 = 50_000;

/// The hide script's function.
const HIDE: &str = include_str!("fixed_hide.js");
/// The show script's function.
const SHOW: &str = include_str!("fixed_show.js");

/// The hide script: answers `{hidden}`, the elements hidden now.
pub fn hide() -> String {
    format!("({}\n)({KEPT:?},{MAX_ELEMENTS})", HIDE.trim_end())
}

/// The show script: answers `{shown}`, the elements whose style it put back.
pub fn show() -> String {
    format!("({}\n)({KEPT:?})", SHOW.trim_end())
}

/// The count `key` of an answer of [`hide`] or [`show`]; `None` for anything else.
pub fn count(value: &Value, key: &str) -> Option<u32> {
    let count = value.get(key)?.as_u64()?;
    Some(u32::try_from(count).unwrap_or(u32::MAX))
}

#[cfg(test)]
#[path = "fixed_script_tests.rs"]
mod tests;
