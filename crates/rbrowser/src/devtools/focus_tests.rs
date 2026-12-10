use std::time::Instant;

use super::*;
use crate::test_support::core;
use crate::test_support::leader;

#[test]
fn devtools_browsers_report_the_devtools_focus() {
    assert_eq!(KeySource::Shell.focus(), Focus::Shell);
    assert_eq!(KeySource::View.focus(), Focus::View);
    assert_eq!(KeySource::Devtools.focus(), Focus::Devtools);
}

#[tokio::test]
async fn disable_in_devtools_lets_devtools_keys_through_and_off_takes_the_leader() {
    let core = core();
    let focus = KeySource::Devtools.focus();
    // On (the default): the leader reaches DevTools untouched.
    assert!(core.user_settings().shortcuts.disable_in_devtools);
    assert!(!core.on_key_down(focus, leader(), Instant::now()));
    // A grid view still takes it.
    assert!(core.on_key_down(KeySource::View.focus(), leader(), Instant::now()));
    // Off: rBrowser's shortcuts work while DevTools have focus, at once.
    let mut user = core.user_settings();
    user.shortcuts.disable_in_devtools = false;
    core.replace_user_settings(user);
    let later = Instant::now() + std::time::Duration::from_secs(10);
    assert!(core.on_key_down(focus, leader(), later));
    // On again: through again.
    let mut user = core.user_settings();
    user.shortcuts.disable_in_devtools = true;
    core.replace_user_settings(user);
    assert!(!core.on_key_down(focus, leader(), later));
}
