use serde_json::json;

use super::*;

#[test]
fn a_step_sets_the_echo_marker_before_it_scrolls_instantly() {
    let script = step(Some(Scroll { x: 0.0, y: 852.5 }), 1000).expect("a script");
    let marker = script
        .find(r#"agent.command({"cmd":"replay","ms":1000})"#)
        .expect("the marker");
    let scroll = script
        .find("window.scrollTo({left:0,top:852.5,behavior:'instant'})")
        .expect("the scroll");
    assert!(marker < scroll, "{script}");
    assert!(script.contains(&format!("globalThis.{AGENT_GLOBAL}")));
    assert!(script.contains("requestAnimationFrame"));
}

#[test]
fn a_read_does_not_scroll_and_a_position_is_always_a_number() {
    let read = step(None, 1000).expect("a script");
    assert!(!read.contains("scrollTo"), "{read}");
    assert!(read.contains("scrollHeight"));
    let odd = step(
        Some(Scroll {
            x: f64::NAN,
            y: f64::INFINITY,
        }),
        1000,
    )
    .expect("a script");
    assert!(odd.contains("scrollTo({left:0,top:0,"), "{odd}");
}

#[test]
fn the_settle_gives_up_after_its_time() {
    let script = settle(Duration::from_millis(2500));
    assert!(
        script.ends_with(&format!(
            ")(2500,{QUIET_MS},{MAX_QUIET_MS},{MAX_ELEMENTS},{MAX_BACKGROUNDS})"
        )),
        "{script}"
    );
    assert!(script.starts_with('('), "one expression: {script}");
    assert!(!script.trim_end().ends_with(';'));
}

#[test]
fn the_settle_waits_for_a_quiet_page_then_ends_the_animations_then_waits_for_the_images() {
    // RB-099-31: a reveal run again on the way back (or held at its start by the capture's
    // freeze), an image `<picture>` or `srcset` chose anew, a background set by a script.
    let script = settle(Duration::from_millis(100));
    let quiet = script.find("new MutationObserver").expect("the quiet wait");
    let animations = script
        .find("document.getAnimations()")
        .expect("the animations");
    let images = script.find("document.images").expect("the images");
    let backgrounds = script.find("backgroundImage").expect("the backgrounds");
    assert!(
        quiet < animations && animations < images && images < backgrounds,
        "{script}"
    );
    // Only finite animations of the document timeline go to their final look.
    assert!(script.contains("Number.isFinite(end)"));
    assert!(script.contains("animation.timeline !== document.timeline"));
    assert!(script.contains("animation.currentTime = end - 1"));
    // Every image is waited for with decode(), a broken one counts as done.
    assert!(script.contains("decode()"));
    assert!(script.contains(".catch("));
    assert!(script.contains("pending:"));
}

#[test]
fn the_settle_is_bounded() {
    const { assert!(QUIET_MS < MAX_QUIET_MS) };
    assert!(u128::from(MAX_QUIET_MS) < crate::capture::lazy::DEADLINE.as_millis());
    const { assert!(MAX_ELEMENTS >= 1000 && MAX_BACKGROUNDS >= 10) };
}

#[test]
fn answers_are_read_and_anything_else_is_refused() {
    let answer = json!({ "x": 0, "y": 120.5, "height": 4000, "viewport": 852 });
    assert_eq!(
        seen(&answer),
        Some(Seen {
            at: Scroll { x: 0.0, y: 120.5 },
            height: 4000.0,
            viewport: 852.0
        })
    );
    assert_eq!(seen(&json!({ "token": 3 })), None);
    assert_eq!(seen(&json!(true)), None);
    assert_eq!(
        seen(&json!({ "x": 0, "y": 0, "height": 10, "viewport": 0 })),
        None
    );
    assert_eq!(pending(&json!({ "pending": 3 })), Some(3));
    assert_eq!(pending(&json!({ "pending": -1 })), None);
    assert_eq!(pending(&json!(null)), None);
}
