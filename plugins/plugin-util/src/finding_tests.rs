use rb_plugin_api::{Finding, Severity};
use serde_json::json;

use super::*;

fn finding() -> Finding {
    Finding {
        rule: "font.small".to_owned(),
        severity: Severity::Warning,
        message: "plugin.fonts.findings.small".to_owned(),
        params: vec![("size".to_owned(), "11".to_owned())],
        view: Some(2),
        path: Some("/a".to_owned()),
        url: Some("https://x.test/a".to_owned()),
        ..Finding::default()
    }
}

#[test]
fn the_params_are_an_object_of_strings() {
    assert_eq!(Value::Object(params(&finding())), json!({ "size": "11" }));
}

#[test]
fn a_finding_answers_its_common_fields() {
    assert_eq!(
        Value::Object(to_json(&finding())),
        json!({
            "rule": "font.small",
            "severity": "warning",
            "message": "plugin.fonts.findings.small",
            "params": { "size": "11" },
            "view": 2,
            "path": "/a",
        })
    );
}

#[test]
fn data_reads_as_json_or_is_none() {
    let mut with = finding();
    with.data = Some("{\"a\":1}".to_owned());
    assert_eq!(data(&with), Some(json!({ "a": 1 })));
    with.data = Some("{".to_owned());
    assert_eq!(data(&with), None);
    assert_eq!(data(&finding()), None);
}
