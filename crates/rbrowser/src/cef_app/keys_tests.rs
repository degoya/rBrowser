use super::takes_shortcuts;

#[test]
fn a_key_dispatched_into_a_view_runs_no_shortcut() {
    // Windows: no native event.
    assert!(!takes_shortcuts(true, true, false));
    // Every platform: a key sent over CDP to the view is in flight (RB-100-18).
    assert!(!takes_shortcuts(true, false, true));
    assert!(!takes_shortcuts(true, true, true));
}

#[test]
fn a_typed_key_and_every_shell_key_run_shortcuts() {
    assert!(takes_shortcuts(true, false, false));
    for no_native_event in [false, true] {
        for in_flight in [false, true] {
            assert!(takes_shortcuts(false, no_native_event, in_flight));
        }
    }
}
