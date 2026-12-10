//! The colour picker's own reading on top of `plugin_util::color` (whose tests cover the sRGB
//! forms, blending and contrast): `hsl()`, `oklch()`, and what still is refused.

use super::*;

#[test]
fn the_srgb_forms_still_parse() {
    assert_eq!(
        parse("  RGB(1,2,3)  "),
        Some(Rgba {
            r: 1.0,
            g: 2.0,
            b: 3.0,
            a: 1.0
        })
    );
    assert_eq!(parse("transparent"), Some(Rgba::TRANSPARENT));
    assert_eq!(parse("#777").map(Rgba::hex), Some("#777777".to_owned()));
}

#[test]
fn what_is_no_srgb_colour_is_refused() {
    for text in [
        "",
        "red",
        "hsl(1, 2)",
        "oklch(50%)",
        "lab(50% 10 10)",
        "rgb(1, 2)",
        "rgb(1, 2, 3, 4, 5)",
        "rgb(a, b, c)",
        "#12",
        "#gggggg",
        "color(display-p3 1 0 0)",
        "rgb(1, 2, 3",
    ] {
        assert_eq!(parse(text), None, "{text:?}");
    }
    assert_eq!(parse(&"9".repeat(500)), None);
}

#[test]
fn hsl_and_oklch_parse_as_the_panel_takes_them() {
    let near = |text: &str, r: f64, g: f64, b: f64| {
        let color = parse(text).unwrap_or_else(|| panic!("{text}"));
        assert!(
            (color.r - r).abs() < 0.6 && (color.g - g).abs() < 0.6 && (color.b - b).abs() < 0.6,
            "{text}: {color:?}"
        );
    };
    near("hsl(0, 100%, 50%)", 255.0, 0.0, 0.0);
    near("hsl(120deg 100% 25%)", 0.0, 127.5, 0.0);
    near("hsla(240, 100%, 50%, 0.5)", 0.0, 0.0, 255.0);
    assert_eq!(parse("hsl(0 0% 100% / 50%)").map(|c| c.a), Some(0.5));
    near("oklch(62.796% 0.25768 29.2339)", 255.0, 0.0, 0.0);
    near("oklch(0.62796 0.25768 29.2339)", 255.0, 0.0, 0.0);
    near("oklch(100% 0 0)", 255.0, 255.0, 255.0);
    assert_eq!(parse("oklch(0% 0 0 / 0.25)").map(|c| c.a), Some(0.25));
}
