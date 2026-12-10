use serde_json::json;

use super::*;

#[test]
fn the_session_asks_for_nothing_insecure() {
    let command = session_new();
    assert_eq!(command.method, "session.new");
    let always = &command.params["capabilities"]["alwaysMatch"];
    assert_eq!(always["acceptInsecureCerts"], false);
    assert_eq!(always["unhandledPromptBehavior"]["default"], "ignore");
}

#[test]
fn the_subscription_names_the_events() {
    assert_eq!(
        subscribe(&["script.message"]).params,
        json!({ "events": ["script.message"] })
    );
}

#[test]
fn the_window_goes_where_it_is_told() {
    let rect = WindowRect {
        x: -10,
        y: 20,
        width: 400,
        height: 900,
    };
    assert_eq!(
        set_client_window_state("w1", rect).params,
        json!({ "clientWindow": "w1", "state": "normal", "x": -10, "y": 20, "width": 400, "height": 900 })
    );
}

#[test]
fn the_version_is_read_and_checked() {
    let answer = json!({ "sessionId": "s", "capabilities": { "browserName": "firefox", "browserVersion": "159.0.1" } });
    assert_eq!(browser_version(&answer), Some("159.0.1".to_owned()));
    assert_eq!(check_version("159.0.1", 140), Ok(()));
    assert_eq!(check_version("140.0esr", 140), Ok(()));
    assert_eq!(
        check_version("128.5.0", 140),
        Err(BidiError::TooOld {
            found: "128.5.0".to_owned(),
            min: 140,
        })
    );
    assert!(
        check_version("nightly", 140).is_ok(),
        "an unreadable version is given the benefit of the doubt"
    );
}

#[test]
fn where_a_window_is_is_read_from_the_client_windows() {
    assert_eq!(get_client_windows().method, "browser.getClientWindows");
    assert_eq!(get_client_windows().params, json!({}));
    let answer = json!({ "clientWindows": [
        { "clientWindow": "w0", "state": "normal", "active": false, "x": 0, "y": 0, "width": 800, "height": 600 },
        { "clientWindow": "w1", "state": "normal", "active": true, "x": -1910, "y": 40, "width": 500, "height": 900 },
        { "clientWindow": "w2", "state": "minimized", "active": false, "x": -32000, "y": -32000, "width": 160, "height": 28 },
    ]});
    assert_eq!(
        client_window_rect(&answer, "w1"),
        Some(WindowRect {
            x: -1910,
            y: 40,
            width: 500,
            height: 900,
        })
    );
    // Not a normal window, not there, or an answer without one: nothing to keep.
    assert_eq!(client_window_rect(&answer, "w2"), None);
    assert_eq!(client_window_rect(&answer, "w9"), None);
    assert_eq!(client_window_rect(&json!({}), "w1"), None);
    let broken = json!({ "clientWindows": [
        { "clientWindow": "w1", "state": "normal", "x": 0, "y": 0, "width": -5, "height": 900 },
    ]});
    assert_eq!(client_window_rect(&broken, "w1"), None);
}
