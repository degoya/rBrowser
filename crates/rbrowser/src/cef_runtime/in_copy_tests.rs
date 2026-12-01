use super::*;
use crate::cef_runtime::test_support::write;

const SOURCE: &str = "/home/a/cef/build";

fn entry(path: &str, len: u64, mtime: u64) -> Entry {
    Entry {
        path: path.to_owned(),
        len,
        mtime: Some(mtime),
        sha256: format!("{len:064}"),
    }
}

fn state() -> SourceState {
    SourceState {
        runtime: vec![entry("libcef.so", 10, 1)],
        program: vec![entry("rbrowser", 20, 2)],
    }
}

fn confirmed() -> Confirmation {
    Confirmation::new(SOURCE, "ab", &digest(&state().runtime))
}

#[test]
fn a_copy_runs_on_while_setting_confirmation_and_installation_are_the_same() {
    let now = [entry("rbrowser", 20, 2)];
    assert!(is_current(
        SOURCE,
        SOURCE,
        Some(&confirmed()),
        Some(&state()),
        &now
    ));
}

#[test]
fn a_cleared_or_changed_setting_sends_the_start_back() {
    let now = [entry("rbrowser", 20, 2)];
    assert!(!is_current(
        "",
        SOURCE,
        Some(&confirmed()),
        Some(&state()),
        &now
    ));
    assert!(!is_current(
        "/home/a/cef/other",
        SOURCE,
        Some(&confirmed()),
        Some(&state()),
        &now
    ));
}

#[test]
fn a_withdrawn_or_other_confirmation_sends_the_start_back() {
    let now = [entry("rbrowser", 20, 2)];
    assert!(!is_current(SOURCE, SOURCE, None, Some(&state()), &now));
    let other = Confirmation::new(SOURCE, "ab", &"9".repeat(64));
    assert!(!is_current(
        SOURCE,
        SOURCE,
        Some(&other),
        Some(&state()),
        &now
    ));
    assert!(!is_current(SOURCE, SOURCE, Some(&confirmed()), None, &now));
}

#[test]
fn an_updated_installation_sends_the_start_back() {
    let updated = [entry("rbrowser", 21, 2)];
    assert!(!is_current(
        SOURCE,
        SOURCE,
        Some(&confirmed()),
        Some(&state()),
        &updated
    ));
    let touched = [entry("rbrowser", 20, 3)];
    assert!(!is_current(
        SOURCE,
        SOURCE,
        Some(&confirmed()),
        Some(&state()),
        &touched
    ));
}

#[test]
fn the_installations_files_are_read_by_the_recorded_paths() {
    let dir = tempfile::tempdir().expect("temp dir");
    write(&dir.path().join("rbrowser"), "0123456789");
    let now = program_now(&state(), dir.path());
    assert_eq!(now.len(), 1);
    assert_eq!(now[0].len, 10);
    let missing = program_now(&state(), &dir.path().join("nowhere"));
    assert_eq!(missing[0].len, u64::MAX);
}
