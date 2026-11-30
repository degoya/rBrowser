use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::*;

fn missing() -> CoreError {
    CoreError::new("errors.recorder.not_found", "no recording named \"login\"")
        .with("name", "login")
}

#[test]
fn the_failure_message_is_the_code_its_params_and_the_english_text() {
    let text = missing().failure_message();
    let value: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(
        value,
        json!({
            "code": "errors.recorder.not_found",
            "params": { "name": "login" },
            "message": "no recording named \"login\""
        })
    );
}

#[test]
fn a_failure_message_reads_back_as_the_same_error() {
    assert_eq!(
        CoreError::from_failure_message(&missing().failure_message()),
        Some(missing())
    );
}

#[test]
fn a_code_without_params_writes_none() {
    let text = CoreError::new("errors.ipc.window_closed", "the window is closed").failure_message();
    let value: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(value.get("params"), None);
}

#[test]
fn a_plain_message_is_no_coded_error() {
    assert_eq!(
        CoreError::from_failure_message("the window is closed"),
        None
    );
    assert_eq!(CoreError::from_failure_message(""), None);
    // JSON, but not of this shape, or a code that is no i18n key.
    assert_eq!(CoreError::from_failure_message(r#"{"a":1}"#), None);
    assert_eq!(
        CoreError::from_failure_message(r#"{"code":"Not a key","message":"x"}"#),
        None
    );
}

#[test]
fn the_english_text_is_what_it_displays() {
    assert_eq!(missing().to_string(), "no recording named \"login\"");
}

#[test]
fn as_a_notification_argument_the_text_stays_and_the_code_rides_beside_it() {
    let mut args = BTreeMap::new();
    missing().put_arg(&mut args, "error");
    assert_eq!(
        args.get("error").map(String::as_str),
        Some("no recording named \"login\"")
    );
    let coded: Value =
        serde_json::from_str(args.get("error@code").expect("coded beside it")).expect("json");
    assert_eq!(
        coded,
        json!({ "code": "errors.recorder.not_found", "params": { "name": "login" } })
    );
    assert_eq!(coded_arg(&args, "error"), Some(missing()));
}

#[test]
fn a_plain_argument_has_no_coded_form() {
    let args: BTreeMap<String, String> = [("error".to_owned(), "disk full".to_owned())].into();
    assert_eq!(coded_arg(&args, "error"), None);
}

#[test]
fn each_error_placeholder_has_its_coded_name() {
    for arg in [
        ErrorArg::Error,
        ErrorArg::Reason,
        ErrorArg::Message,
        ErrorArg::Detail,
    ] {
        assert_eq!(
            arg.coded_name(),
            format!("{}{CODED_ARG_SUFFIX}", arg.name()),
            "{arg:?}"
        );
    }
    assert_eq!(ErrorArg::Reason.name(), "reason");
}

#[test]
fn the_notice_pair_reads_back_as_the_error() {
    let [text, coded] = missing().notice_args(ErrorArg::Reason);
    assert_eq!(text, ("reason", "no recording named \"login\"".to_owned()));
    assert_eq!(coded.0, "reason@code");
    let args: BTreeMap<String, String> = [text, coded]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    assert_eq!(coded_arg(&args, "reason"), Some(missing()));
}

#[test]
fn a_free_text_is_coded_as_its_detail() {
    let error = CoreError::detail("net::ERR_NAME_NOT_RESOLVED");
    assert_eq!(error.code, "errors.detail");
    assert_eq!(error.message, "net::ERR_NAME_NOT_RESOLVED");
    assert_eq!(
        error.params.get("detail").map(String::as_str),
        Some("net::ERR_NAME_NOT_RESOLVED")
    );
}
