use super::*;
use serde_json::json;

fn issues_of(value: Value) -> Vec<ConfigIssue> {
    match validate(value) {
        Err(ConfigError::Invalid(issues)) => issues,
        other => panic!("expected issues, got {other:?}"),
    }
}

fn base() -> Value {
    json!({
        "version": 1,
        "breakpoints": [
            { "id": "mobile", "width": 393, "height": 852 },
            { "id": "desktop", "width": 1440, "height": 900 }
        ],
        "layout": { "columns": 2, "rows": 1, "cells": [
            { "breakpoint": "mobile", "col": 1, "row": 1 },
            { "breakpoint": "desktop", "col": 2, "row": 1 }
        ] }
    })
}

#[test]
fn a_consistent_config_passes() {
    let config = validate(base()).expect("valid");
    assert_eq!(config.breakpoints.len(), 2);
}

#[test]
fn a_duplicate_breakpoint_id_is_reported_at_the_second_id() {
    let mut value = base();
    value["breakpoints"][1]["id"] = json!("mobile");
    value["layout"]["cells"][1]["breakpoint"] = json!("mobile");
    let issues = issues_of(value);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].path, "/breakpoints/1/id");
    assert_eq!(issues[0].key, "config.error.duplicate_id");
}

#[test]
fn an_unknown_cell_breakpoint_is_reported_at_the_cell() {
    let mut value = base();
    value["layout"]["cells"][1]["breakpoint"] = json!("tablet");
    let issues = issues_of(value);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].path, "/layout/cells/1/breakpoint");
    assert_eq!(issues[0].key, "config.error.unknown_breakpoint");
}

#[test]
fn a_cell_outside_the_grid_is_reported_at_the_cell() {
    let mut value = base();
    value["layout"]["cells"][1]["colSpan"] = json!(2);
    let issues = issues_of(value);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].path, "/layout/cells/1");
    assert_eq!(issues[0].key, "config.error.cell_outside_grid");

    let mut value = base();
    value["layout"]["cells"][0]["row"] = json!(0);
    assert_eq!(issues_of(value)[0].path, "/layout/cells/0");
}

#[test]
fn all_rule_problems_are_reported_together() {
    let mut value = base();
    value["breakpoints"][1]["id"] = json!("mobile");
    value["layout"]["cells"][1] = json!({ "breakpoint": "mobile", "col": 3, "row": 1 });
    value["layout"]["cells"][0]["zoom"] = json!(2.0);
    value["layouts"] =
        json!({ "default": "nope", "presets": { "f": { "mode": "focus", "focus": "x" } } });
    let keys: Vec<String> = issues_of(value).into_iter().map(|i| i.key).collect();
    assert_eq!(
        keys,
        [
            "config.error.duplicate_id",
            "config.error.zoom_range",
            "config.error.cell_outside_grid",
            "config.error.unknown_preset",
            "config.error.unknown_breakpoint",
        ]
    );
}

#[test]
fn a_preset_layout_is_checked_like_the_main_one() {
    let mut value = base();
    value["layouts"] = json!({ "presets": { "a/b": { "layout": { "columns": 1, "rows": 1,
        "cells": [{ "breakpoint": "mobile", "col": 2, "row": 1 }] } } } });
    let issues = issues_of(value);
    assert_eq!(issues[0].path, "/layouts/presets/a~1b/layout/cells/0");
}

#[test]
fn sessions_must_be_listed_except_default() {
    let mut value = base();
    value["breakpoints"][0]["session"] = json!("default");
    value["breakpoints"][1]["session"] = json!("admin");
    let issues = issues_of(value.clone());
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].path, "/breakpoints/1/session");
    value["sessions"] = json!(["admin"]);
    validate(value).expect("listed session is valid");
}

#[test]
fn a_type_error_names_its_json_pointer() {
    let mut value = base();
    value["layout"]["cells"][1]["col"] = json!("two");
    let issues = issues_of(value);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].path, "/layout/cells/1/col");
    assert_eq!(issues[0].key, "config.error.invalid_value");

    let mut value = base();
    value["sync"] = json!({ "scroll": "yes" });
    assert_eq!(issues_of(value)[0].path, "/sync/scroll");
}

#[test]
fn a_missing_required_field_names_its_object() {
    let mut value = base();
    value["breakpoints"][0]
        .as_object_mut()
        .expect("object")
        .remove("id");
    let issues = issues_of(value);
    assert_eq!(issues[0].path, "/breakpoints/0");
    assert!(issues[0].message.contains("id"), "{}", issues[0].message);
}

/// The start URL and the environments' URLs open in every view: only `http`/`https`, so an
/// untrusted repository cannot point the grid at `file:`, `data:` or `javascript:` (charge-4
/// review, finding 2). The check refuses them for the settings window and `config_set` alike.
#[test]
fn the_start_url_and_the_environment_urls_must_be_http_or_https() {
    let mut value = base();
    value["startUrl"] = json!("file:///C:/Users/me/");
    value["environments"] = json!([
        { "id": "local", "url": "http://localhost:3000" },
        { "id": "phish", "url": "data:text/html,<h1>login</h1>" },
        { "id": "script", "url": "javascript:alert(1)" }
    ]);
    let issues = issues_of(value);
    let keys: Vec<_> = issues
        .iter()
        .map(|issue| (issue.path.as_str(), issue.key.as_str()))
        .collect();
    assert_eq!(
        keys,
        [
            ("/startUrl", START_URL_KEY),
            ("/environments/1/url", ENVIRONMENT_URL_KEY),
            ("/environments/2/url", ENVIRONMENT_URL_KEY),
        ]
    );
    let mut value = base();
    value["startUrl"] = json!("https://example.com/app?x=1");
    value["environments"] = json!([{ "id": "local", "url": "HTTP://127.0.0.1:8080/" }]);
    validate(value).expect("http and https pass");
}

#[test]
fn a_breakpoint_colour_is_rrggbb() {
    let mut value = base();
    value["breakpoints"][0]["color"] = json!("#22c55e");
    let config = validate(value).expect("valid");
    assert_eq!(config.breakpoints[0].color.as_deref(), Some("#22c55e"));
    assert_eq!(config.breakpoints[1].color, None);

    let mut value = base();
    value["breakpoints"][1]["color"] = json!("green");
    let issues = issues_of(value);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].path, "/breakpoints/1/color");
    assert_eq!(issues[0].key, "config.error.breakpoint_color");
}

/// RB-090-65: `environments[].assetOrigins` are what the portal forwards beside the page, so
/// each is an `http` origin and nothing more - no path, no query, no user info, no other scheme.
#[test]
fn an_asset_origin_is_a_bare_http_origin() {
    let mut value = base();
    value["environments"] = json!([{
        "id": "local",
        "url": "http://localhost:8000",
        "assetOrigins": [
            "http://localhost:5173",
            "http://[::1]:5173/",
            "HTTP://127.0.0.1:5174",
            "https://localhost:5173",
            "http://localhost:5173/build",
            "http://user:pw@localhost:5173",
            "http://localhost:5173?x=1",
            "file:///C:/app",
            "http://"
        ]
    }]);
    let issues = issues_of(value);
    let found: Vec<(String, String)> = issues
        .iter()
        .map(|issue| (issue.path.clone(), issue.key.clone()))
        .collect();
    let expected: Vec<(String, String)> = (3..9)
        .map(|index| {
            (
                format!("/environments/0/assetOrigins/{index}"),
                ASSET_ORIGIN_KEY.to_owned(),
            )
        })
        .collect();
    assert_eq!(found, expected);
    let mut value = base();
    value["environments"] = json!([{
        "id": "local",
        "url": "http://localhost:8000",
        "assetOrigins": ["http://localhost:5173", "http://[::1]:5173/"]
    }]);
    let config = validate(value).expect("bare http origins pass");
    assert_eq!(config.environments[0].asset_origins.len(), 2);
}

#[test]
fn a_bare_http_origin_is_recognised() {
    assert!(is_http_origin("http://localhost:5173"));
    assert!(is_http_origin("http://[::1]:5173/"));
    assert!(is_http_origin("Http://192.168.1.4"));
    assert!(!is_http_origin("https://localhost"));
    assert!(!is_http_origin("http://localhost/x"));
    assert!(!is_http_origin("http://a@localhost"));
    assert!(!is_http_origin("http://localhost#x"));
    assert!(!is_http_origin("http://"));
    assert!(!is_http_origin("http://local host"));
    assert!(!is_http_origin("ht"));
}

/// S7 (RB-090-06): the portal forwards an asset origin to the devices, so it lies on this
/// machine - the rule of the portal's own offer: `localhost`, `127.0.0.1` or `[::1]`. One off
/// this machine is dropped at load with a warning (code review item 4: an older config still
/// loads), never an error.
#[test]
fn an_asset_origin_off_this_machine_is_dropped_with_a_warning() {
    let mut value = base();
    value["environments"] = json!([{
        "id": "local",
        "url": "http://localhost:8000",
        "assetOrigins": [
            "http://localhost:5173",
            "http://LocalHost",
            "http://127.0.0.1:5174/",
            "http://[::1]:5173",
            "http://192.168.1.4:5173",
            "http://host.docker.internal:5173",
            "http://localhost.evil.example:5173",
            "http://127.0.0.2:5173",
            "http://[::2]:5173"
        ]
    }]);
    let warnings = strip_foreign_asset_origins(&mut value);
    let found: Vec<(String, String)> = warnings
        .iter()
        .map(|issue| (issue.path.clone(), issue.key.clone()))
        .collect();
    let expected: Vec<(String, String)> = (4..9)
        .map(|index| {
            (
                format!("/environments/0/assetOrigins/{index}"),
                ASSET_ORIGIN_LOOPBACK_KEY.to_owned(),
            )
        })
        .collect();
    assert_eq!(found, expected);
    assert!(
        warnings[1]
            .message
            .contains("http://host.docker.internal:5173")
    );
    let config = validate(value).expect("the rest validates");
    assert_eq!(
        config.environments[0].asset_origins,
        [
            "http://localhost:5173",
            "http://LocalHost",
            "http://127.0.0.1:5174/",
            "http://[::1]:5173"
        ]
    );
}

#[test]
fn a_loopback_http_origin_is_recognised() {
    assert!(is_loopback_http_origin("http://localhost:5173"));
    assert!(is_loopback_http_origin("http://127.0.0.1"));
    assert!(is_loopback_http_origin("http://[::1]:5173/"));
    assert!(!is_loopback_http_origin("http://10.0.0.1:5173"));
    assert!(!is_loopback_http_origin("http://localhost@evil.example"));
    assert!(!is_loopback_http_origin("https://localhost:5173"));
    assert!(!is_loopback_http_origin("http://[::1]evil:5173"));
}
