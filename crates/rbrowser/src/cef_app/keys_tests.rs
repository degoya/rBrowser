use super::takes_shortcuts;

#[test]
fn a_key_dispatched_into_a_view_runs_no_shortcut() {
    assert!(!takes_shortcuts(true, true));
}

#[test]
fn a_typed_key_and_every_shell_key_run_shortcuts() {
    assert!(takes_shortcuts(true, false));
    assert!(takes_shortcuts(false, false));
    assert!(takes_shortcuts(false, true));
}
