use super::*;

const NONE: &[&str] = &[];

#[test]
fn a_served_first_party_plugin_that_is_not_switched_off_is_active() {
    assert_eq!(active_answer("error-report", Some(NONE), true), "true");
    assert_eq!(active_answer("structured-data", Some(NONE), true), "true");
}

#[test]
fn a_first_party_plugin_that_is_not_installed_is_not_active() {
    assert_eq!(active_answer("structured-data", Some(NONE), false), "false");
}

#[test]
fn a_switched_off_first_party_plugin_is_not_active() {
    assert_eq!(
        active_answer("error-report", Some(&["error-report"]), true),
        "false"
    );
}

#[test]
fn another_authors_plugin_is_never_named_active() {
    assert_eq!(
        active_answer("someone-elses-plugin", Some(NONE), true),
        "false"
    );
}

#[test]
fn without_a_window_no_peer_is_active() {
    assert_eq!(
        active_answer("error-report", None::<&[&str]>, true),
        "false"
    );
}
