use tiny_skia::{IntSize, Pixmap};

use super::*;
use crate::rows::MemoryRows;

fn region(left: u32, top: u32, right: u32, bottom: u32) -> Region {
    Region {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn a_cut_holds_the_pixels_of_its_region_and_reads_no_row_below_it() {
    let (width, height) = (7u32, 9u32);
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&[(x * 30) as u8, (y * 25) as u8, 5, 255]);
        }
    }
    let pixmap =
        Pixmap::from_vec(data, IntSize::from_wh(width, height).expect("size")).expect("pixmap");
    let mut source = MemoryRows { pixmap, next: 0 };
    let mut out = Vec::new();
    cut(&mut source, region(2, 3, 6, 5), &mut out).expect("cut");
    assert_eq!(source.next, 5, "rows up to the region's bottom only");
    let shown = image::load_from_memory(&out).expect("png").into_rgba8();
    assert_eq!(shown.dimensions(), (4, 2));
    for (x, y, pixel) in shown.enumerate_pixels() {
        assert_eq!(
            pixel.0,
            [((x + 2) * 30) as u8, ((y + 3) * 25) as u8, 5, 255]
        );
    }
    assert_eq!(out[25], 2, "an opaque source: RGB");
}

#[test]
fn a_region_is_held_to_the_preview_limits_and_to_the_image() {
    assert!(check(region(0, 0, 16_384, 1_000), 20_000, 20_000).is_ok());
    for (wide, high) in [(16_385, 10), (5_000, 5_001)] {
        let refused = check(region(0, 0, wide, high), 20_000, 20_000).expect_err("too large");
        assert_eq!(
            refused.code(),
            Some("plugin.screenshot-editor.errors.region_too_large")
        );
        assert_eq!(refused.param("max_side"), Some("16384"));
        assert_eq!(refused.param("max_pixels"), Some("25000000"));
    }
    for outside in [
        region(0, 0, 101, 10),
        region(0, 0, 10, 81),
        region(5, 0, 5, 10),
        region(6, 0, 5, 10),
        region(0, 9, 10, 2),
    ] {
        let refused = check(outside, 100, 80).expect_err("outside");
        assert_eq!(
            refused.code(),
            Some("plugin.screenshot-editor.errors.region_outside")
        );
        assert_eq!(refused.param("width"), Some("100"));
        assert_eq!(refused.param("height"), Some("80"));
    }
}

#[test]
fn a_region_is_named_by_its_sides() {
    let name = region(1, 2, 3, 4).name();
    assert_eq!(name, "1-2-3-4");
    assert!(crate::slots::name_ok(&name));
}
