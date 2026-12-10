//! RB-100-68: the colour picker answers `$pages` - `false` only when the pipette, the element
//! choice, the long lines and the palette's marks have all ended.

use rb_plugin_api::feature::Feature;
use serde_json::{Value, json};

use super::*;
use crate::testing::FakeHost;
use crate::{ColorPicker, measure, page, palette};

/// A project with one Chromium view, 4, whose collector answers a paragraph of `chars`
/// characters per line (above `warnAbove` from 81 on).
fn host(chars: u64) -> FakeHost {
    let mut host = FakeHost::with_project();
    host.view(4, "chromium");
    let lines: Vec<Value> = (0..3)
        .map(|at| json!({ "chars": chars, "x": 0, "y": at * 20, "width": 600, "height": 20 }))
        .collect();
    host.evaluate.insert(
        4,
        json!({ "elements": [{ "path": "p", "lines": lines }], "truncated": false }).to_string(),
    );
    host
}

fn from_page(host: &mut FakeHost, message: Value) -> Value {
    page::handle(host, &json!({ "view": 4, "message": message })).expect("answered")
}

fn start(host: &mut FakeHost) -> Value {
    from_page(host, json!({ "type": "start" }))
}

fn pick(host: &mut FakeHost) -> Value {
    crate::pick(host, &json!({}))
}

fn take(host: &mut FakeHost) -> Value {
    host.answer(
        "Page.captureScreenshot",
        json!({ "data": crate::pixels::tests::png_base64(40, 30, |_, _| [0x76, 0x76, 0x76]) }),
    );
    let map = json!({ "left": 0, "top": 0, "scale": 1.0, "width": 40, "height": 30 });
    from_page(
        host,
        json!({ "type": "take", "x": 10, "y": 20, "width": 40, "height": 30, "dpr": 1,
                "scrollX": 0, "scrollY": 0, "map": map }),
    )
}

#[test]
fn with_nothing_shown_the_start_request_says_the_scripts_are_not_needed() {
    let mut host = host(40);
    assert_eq!(start(&mut host), json!({ "$pages": false }));
    // The start request writes nothing.
    assert!(host.out.as_ref().is_some_and(|out| out.is_empty()));
}

#[test]
fn a_running_pipette_keeps_the_scripts_until_esc_or_a_take() {
    let mut host = host(40);
    assert_eq!(pick(&mut host)["$pages"], true);
    assert_eq!(start(&mut host)["$pages"], true, "another document starts");
    let stopped = from_page(&mut host, json!({ "type": "stopped" }));
    assert_eq!(stopped["$pages"], false);
    // The answer's other posts stay: the panel and the status bar.
    assert_eq!(stopped["$post"][1]["target"], "panel");
    assert_eq!(start(&mut host)["$pages"], false);

    assert_eq!(pick(&mut host)["$pages"], true);
    let taken = take(&mut host);
    assert_eq!(taken["$post"][0]["message"]["type"], "picked");
    assert_eq!(taken["$pages"], false);
}

#[test]
fn the_panel_s_second_click_ends_the_pipette_and_the_scripts() {
    let mut host = host(40);
    let started = ColorPicker
        .run_command(&mut host, "pick", "{}")
        .expect("pick");
    assert!(started.contains("\"$pages\":true"), "{started}");
    let ended = ColorPicker
        .run_command(&mut host, "pick", r#"{"stop":true}"#)
        .expect("stop");
    assert!(ended.contains("\"$pages\":false"), "{ended}");
}

#[test]
fn marks_shown_keep_the_scripts_after_the_pipette_ends() {
    let mut host = host(40);
    let marked =
        palette::tool(&mut host, &json!({ "mark": ["rgb(118, 118, 118)"] })).expect("mark");
    assert_eq!(marked["$pages"], true);
    pick(&mut host);
    assert_eq!(
        from_page(&mut host, json!({ "type": "stopped" }))["$pages"],
        true
    );
    assert_eq!(start(&mut host)["$pages"], true);
    let unmarked = palette::tool(&mut host, &json!({ "mark": [] })).expect("unmark");
    assert_eq!(unmarked["$pages"], false);
    assert_eq!(start(&mut host)["$pages"], false);
}

#[test]
fn long_lines_keep_the_scripts_until_they_are_cleared() {
    let mut host = host(120);
    let measured = measure::tool(&mut host, &json!({})).expect("measured");
    assert_eq!(measured["$pages"], true);
    pick(&mut host);
    assert_eq!(take(&mut host)["$pages"], true, "the lines are still shown");
    let cleared = measure::tool(&mut host, &json!({ "clear": true })).expect("cleared");
    assert_eq!(cleared["$pages"], false);
}

#[test]
fn a_start_request_changes_nothing_recorded() {
    // The start request is also the woken scripts' first call, which brings them the posts that
    // woke them: it cannot tell a new document from those, so it resets nothing. A `false` here
    // would take the lines away the moment they are drawn (the later call decides).
    let mut host = host(120);
    assert_eq!(start(&mut host)["$pages"], false, "the scripts are out");
    let measured = measure::tool(&mut host, &json!({})).expect("measured");
    assert_eq!(measured["$pages"], true, "the `lines` post wakes them");
    assert_eq!(start(&mut host)["$pages"], true, "their first call");
    assert_eq!(Shown::load(&mut host).map(|shown| shown.lines), Some(true));
}

#[test]
fn a_measurement_without_long_lines_marks_nothing() {
    let mut long = host(120);
    let mut short = host(40);
    let measured = measure::tool(&mut short, &json!({})).expect("measured");
    assert_eq!(measured["$pages"], false);
    // In one view only: another view may keep the lines it got before.
    measure::tool(&mut long, &json!({})).expect("measured");
    long.evaluate
        .insert(4, json!({ "elements": [], "truncated": false }).to_string());
    let one = measure::tool(&mut long, &json!({ "target": 4 })).expect("measured");
    assert_eq!(one["$pages"], true);
}

#[test]
fn the_element_choice_keeps_the_scripts_until_an_element_is_chosen() {
    let mut host = host(40);
    let choosing = measure::tool(&mut host, &json!({ "choose": true })).expect("choose");
    assert_eq!(choosing["$pages"], true);
    assert_eq!(start(&mut host)["$pages"], true);
    let chosen = from_page(&mut host, json!({ "type": "chosen", "selector": "p" }));
    assert_eq!(chosen["selector"], "p");
    assert_eq!(
        chosen["$pages"], false,
        "no long lines in the chosen element"
    );
}

#[test]
fn a_pipette_ends_the_element_choice_and_its_end_ends_both() {
    let mut host = host(40);
    measure::tool(&mut host, &json!({ "choose": true })).expect("choose");
    pick(&mut host);
    assert_eq!(
        from_page(&mut host, json!({ "type": "stopped" }))["$pages"],
        false
    );
}

#[test]
fn without_a_project_nothing_is_known_and_the_scripts_stay() {
    let mut host = FakeHost::default();
    host.view(4, "chromium");
    assert_eq!(start(&mut host)["$pages"], true);
    assert_eq!(
        from_page(&mut host, json!({ "type": "stopped" }))["$pages"],
        true
    );
}

#[test]
fn an_unreadable_record_keeps_the_scripts_until_something_ends() {
    let mut host = host(40);
    host.out
        .as_mut()
        .expect("a project")
        .insert(STATE_FILE.to_owned(), b"{\"picking\": 1}".to_vec());
    assert_eq!(start(&mut host)["$pages"], true);
    assert!(host.logged.iter().any(|(level, _)| level == "warn"));
    // The ends of the pipette and the choice leave the lines and the marks it may stand for.
    assert_eq!(
        from_page(&mut host, json!({ "type": "stopped" }))["$pages"],
        true
    );
    measure::tool(&mut host, &json!({ "clear": true })).expect("cleared");
    assert_eq!(start(&mut host)["$pages"], false);
}

#[test]
fn a_start_of_the_plugin_forgets_what_was_shown() {
    let mut fresh = host(40);
    let mut host = host(40);
    pick(&mut host);
    ColorPicker.activate(&mut host).expect("activated");
    assert_eq!(start(&mut host)["$pages"], false);
    // Nothing recorded, nothing written.
    ColorPicker.activate(&mut fresh).expect("activated");
    assert!(fresh.out.as_ref().is_some_and(|out| out.is_empty()));
}

#[test]
fn the_record_reads_back_what_was_written() {
    let shown = Shown {
        picking: true,
        choosing: false,
        lines: true,
        marks: false,
    };
    let text = shown.to_json().to_string();
    assert_eq!(Shown::parse(text.as_bytes()), Some(shown));
    assert_eq!(Shown::parse(b"[]"), None);
    assert_eq!(Shown::parse(b"{\"picking\": true}"), None);
}
