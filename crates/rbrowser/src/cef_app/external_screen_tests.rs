use super::*;

fn cef(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn a_rectangle_with_an_area_is_a_place_and_one_without_is_none() {
    assert_eq!(
        window_rect(&cef(-1920, 0, 1920, 1040)),
        Some(WindowRect {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1040,
        })
    );
    assert_eq!(window_rect(&cef(0, 0, 0, 1040)), None);
    assert_eq!(window_rect(&cef(0, 0, 1920, -1)), None);
}
