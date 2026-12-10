use super::{MAX_NAME_CHARS, MAX_REASON_CHARS, OPEN_KEY, POST_KEY, answer, bad_args, key, unknown};
use crate::{FailureKind, codes};

#[test]
fn the_answer_keys_are_the_hosts() {
    assert_eq!(OPEN_KEY, "$open");
    assert_eq!(POST_KEY, "$post");
}

#[test]
fn a_key_is_below_the_plugins_prefix() {
    assert_eq!(
        key("todo", "errors.bad_args"),
        "plugin.todo.errors.bad_args"
    );
    assert_eq!(key("a11y-axe", "rules.x"), "plugin.a11y-axe.rules.x");
}

#[test]
fn unknown_names_the_contribution() {
    let failure = unknown("nope");
    assert_eq!(failure.kind, FailureKind::NotFound);
    assert_eq!(failure.code.as_deref(), Some(codes::UNKNOWN_CONTRIBUTION));
    assert_eq!(failure.params.get("name").map(String::as_str), Some("nope"));
}

#[test]
fn unknown_always_cuts_the_name() {
    let long = "\u{e9}".repeat(MAX_NAME_CHARS + 10);
    let failure = unknown(&long);
    let name = failure.params.get("name").expect("a name");
    assert_eq!(name.chars().count(), MAX_NAME_CHARS);
    assert_eq!(MAX_NAME_CHARS, 64);
}

#[test]
fn bad_args_is_the_plugins_key_with_a_cut_reason() {
    let failure = bad_args("todo", "arguments");
    assert_eq!(failure.kind, FailureKind::BadData);
    assert_eq!(failure.code.as_deref(), Some("plugin.todo.errors.bad_args"));
    assert_eq!(
        failure.params.get("reason").map(String::as_str),
        Some("arguments")
    );
    let long = "x".repeat(MAX_REASON_CHARS + 1);
    let failure = bad_args("todo", &long);
    let reason = failure.params.get("reason").expect("a reason");
    assert_eq!(reason.chars().count(), MAX_REASON_CHARS);
}

#[test]
fn bad_args_takes_any_displayed_reason() {
    let error = serde_json::from_str::<serde_json::Value>("{").expect_err("no JSON");
    let failure = bad_args("seo", &error);
    assert_eq!(
        failure.params.get("reason").map(String::as_str),
        Some(error.to_string().as_str())
    );
}

#[test]
fn answer_is_the_value_as_text_or_the_failure() {
    let value = serde_json::json!({ "a": 1 });
    assert_eq!(answer(Ok(value)), Ok("{\"a\":1}".to_owned()));
    let failure = unknown("x");
    assert_eq!(
        answer::<serde_json::Value>(Err(failure.clone())),
        Err(failure)
    );
}

mod bound {
    #![allow(
        unreachable_pub,
        reason = "the macro writes a plugin's crate-root functions"
    )]
    const PLUGIN_ID: &str = "bound-test";
    crate::plugin_skeleton!(PLUGIN_ID);

    #[test]
    fn the_macro_binds_key_and_bad_args_to_the_plugin() {
        assert_eq!(key("errors.x"), "plugin.bound-test.errors.x");
        assert_eq!(
            bad_args("why").code.as_deref(),
            Some("plugin.bound-test.errors.bad_args")
        );
    }
}
