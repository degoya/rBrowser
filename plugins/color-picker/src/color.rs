//! sRGB colours as a page's computed style, a screenshot's pixel or a person writes them, and
//! their WCAG 2.x relative luminance and contrast ratio (`(L1 + 0.05) / (L2 + 0.05)`).
//!
//! The one `plugin_util::color` (RB-100-44), shared with the peek plugin, and on top of it
//! `hsl()` and `oklch()` input ([`crate::convert`]). What is no sRGB colour
//! (`color(display-p3 ...)`, a keyword) is refused.

use plugin_util::color::{MAX_COLOR_CHARS, numbers};
pub use plugin_util::color::{Rgba, contrast_ratio, round2};

use crate::convert;

/// Reads `rgb()`/`rgba()` (comma or space syntax), `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`,
/// `transparent`, `color(srgb r g b [/ a])`, `hsl()`/`hsla()` and `oklch()`; anything else is
/// `None`.
#[must_use]
pub fn parse(text: &str) -> Option<Rgba> {
    if text.len() > MAX_COLOR_CHARS {
        return None;
    }
    let lower = text.trim().to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("hsla(")
        .or_else(|| lower.strip_prefix("hsl("))
    {
        return parse_hsl(inner.strip_suffix(')')?);
    }
    if let Some(inner) = lower.strip_prefix("oklch(") {
        return parse_oklch(inner.strip_suffix(')')?);
    }
    plugin_util::color::parse(text)
}

/// `h, s%, l%[, a]` or `h s% l% [/ a]`; the hue may carry `deg`.
fn parse_hsl(inner: &str) -> Option<Rgba> {
    let inner = inner.replace("deg", "");
    let values = numbers(&inner)?;
    let (h, s, l, a) = match values.as_slice() {
        [h, s, l] => (*h, *s, *l, 1.0),
        [h, s, l, a] => (*h, *s, *l, *a),
        _ => return None,
    };
    // `numbers` reads `50%` as 0.5 already; without `%` the numbers are percentages.
    let scale = if inner.contains('%') { 1.0 } else { 0.01 };
    Some(convert::from_hsl(h, s * scale, l * scale, a))
}

/// `L C H [/ a]`: L a percentage or a fraction 0-1, the hue may carry `deg`.
fn parse_oklch(inner: &str) -> Option<Rgba> {
    let inner = inner.replace("deg", "");
    let values = numbers(&inner)?;
    let (l, c, h, a) = match values.as_slice() {
        [l, c, h] => (*l, *c, *h, 1.0),
        [l, c, h, a] => (*l, *c, *h, *a),
        _ => return None,
    };
    // `62.8%` is read as the fraction 0.628 by `numbers`, as `0.628` is.
    Some(convert::from_oklch(l, c, h, a))
}

#[cfg(test)]
#[path = "color_tests.rs"]
mod tests;
