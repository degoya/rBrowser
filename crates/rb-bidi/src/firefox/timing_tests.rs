use std::time::Instant;

use rb_sync::SyncEvent;
use serde_json::json;

use super::*;

fn event(value: serde_json::Value) -> SyncEvent {
    serde_json::from_value(value).expect("a sync event")
}

#[test]
fn every_counter_is_named_once_under_firefox_replay() {
    let mut unique = ALL.to_vec();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), ALL.len());
    assert!(ALL.iter().all(|name| name.starts_with("firefox.replay.")));
    // Apart from the hub's own counters, which run from the routing.
    assert!(ALL.iter().all(|name| !name.starts_with("sync.")));
}

#[test]
fn each_kind_the_replay_plays_has_its_counter() {
    let target =
        json!({ "element": { "kind": "css", "path": "#go" }, "offset": { "x": 0.5, "y": 0.5 } });
    let cases = [
        (
            json!({ "type": "click", "button": "left", "detail": 1, "modifiers": 0, "target": target }),
            Some(CLICK),
        ),
        (
            json!({ "type": "contextmenu", "button": "right", "detail": 1, "modifiers": 0, "target": target }),
            Some(CLICK),
        ),
        (json!({ "type": "hover", "target": target }), Some(HOVER)),
        (
            json!({ "type": "wheel", "deltaX": 0, "deltaY": 120, "deltaMode": 0, "modifiers": 0, "target": target }),
            Some(WHEEL),
        ),
        (
            json!({ "type": "keydown", "key": "a", "code": "KeyA", "keyCode": 65, "location": 0,
                    "repeat": false, "modifiers": 0 }),
            Some(KEY),
        ),
        (
            json!({ "type": "scroll", "x": 0, "y": 10, "maxX": 0, "maxY": 100 }),
            Some(SCROLL),
        ),
        (
            json!({ "type": "change", "checked": true, "target": target }),
            Some(FORM),
        ),
        (json!({ "type": "focus", "target": target }), Some(FOCUS)),
        (
            json!({ "type": "submit", "method": "post", "action": "http://x/", "target": target }),
            None,
        ),
    ];
    for (value, counter) in cases {
        let kind = value["type"].clone();
        assert_eq!(counter_of(&event(value)), counter, "{kind}");
    }
}

#[test]
fn a_replay_is_recorded_under_its_counter() {
    let count = || {
        rb_util::perf::global()
            .snapshot()
            .iter()
            .find(|summary| summary.name == WHEEL)
            .map_or(0, |summary| summary.count)
    };
    let before = count();
    record(WHEEL, Instant::now());
    assert_eq!(count(), before + 1);
}
