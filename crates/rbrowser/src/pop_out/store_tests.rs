use std::collections::BTreeMap;

use rb_engine::external::WindowRect;

use super::*;

fn rect(x: i32, width: i32) -> ScreenRect {
    ScreenRect {
        x,
        y: 40,
        width,
        height: 700,
    }
}

#[test]
fn bounds_are_kept_per_breakpoint_and_read_back() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(STATE_FILE);
    let mut state = load(&path);
    assert_eq!(state.bounds("desktop"), None);
    state.remember("desktop", rect(100, 1200));
    state.remember("mobile", rect(1400, 393));
    save(&path, &state).expect("saved");
    let read = load(&path);
    assert_eq!(read.bounds("desktop"), Some(rect(100, 1200)));
    assert_eq!(read.bounds("mobile"), Some(rect(1400, 393)));
    assert_eq!(read.bounds("tablet"), None);
}

#[test]
fn a_missing_or_broken_file_means_nothing_remembered() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(STATE_FILE);
    assert_eq!(load(&path), PopOutState::default());
    std::fs::write(&path, "{ not json").expect("written");
    assert_eq!(load(&path), PopOutState::default());
}

#[test]
fn unusable_bounds_are_neither_kept_nor_used() {
    let mut state = PopOutState::default();
    // A minimised window reports nonsense.
    state.remember("desktop", rect(-32_000, 0));
    assert_eq!(state.bounds("desktop"), None);
    state.windows.insert(
        "tablet".to_owned(),
        WindowBounds {
            x: 0,
            y: 0,
            width: 100_000,
            height: 700,
        },
    );
    assert_eq!(state.bounds("tablet"), None);
}

#[test]
fn the_file_holds_a_bounded_number_of_breakpoints() {
    let mut state = PopOutState::default();
    for index in 0..(MAX_ENTRIES + 10) {
        state.remember(&format!("bp{index:03}"), rect(10, 800));
    }
    assert_eq!(state.windows.len(), MAX_ENTRIES);
    // The newest is always kept.
    assert!(state.bounds(&format!("bp{:03}", MAX_ENTRIES + 9)).is_some());
}

#[test]
fn windows_closed_at_once_all_keep_their_bounds() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(STATE_FILE);
    let closers: Vec<_> = (0..8)
        .map(|index| {
            let path = path.clone();
            std::thread::spawn(move || {
                remember_and_save(&path, &format!("bp{index}"), rect(10 + index, 800))
                    .expect("saved");
            })
        })
        .collect();
    for closer in closers {
        closer.join().expect("no panic");
    }
    let read = load(&path);
    for index in 0..8 {
        assert_eq!(
            read.bounds(&format!("bp{index}")),
            Some(rect(10 + index, 800)),
            "bp{index} was lost"
        );
    }
}

#[test]
fn remembered_bounds_are_read_from_the_file_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(STATE_FILE);
    let mut state = PopOutState::default();
    state.remember("desktop", rect(100, 1200));
    save(&path, &state).expect("saved");
    warm(&path);
    std::fs::remove_file(&path).expect("removed");
    assert_eq!(
        remembered(&path, "desktop"),
        Some(rect(100, 1200)),
        "served from memory, no file read in the command"
    );
    remember_and_save(&path, "mobile", rect(1400, 393)).expect("saved");
    let read = load(&path);
    assert_eq!(
        read.bounds("desktop"),
        Some(rect(100, 1200)),
        "kept with the new one"
    );
    assert_eq!(remembered(&path, "mobile"), Some(rect(1400, 393)));
}

/// Projects as `crate::engines::window_memory::project_key` names them.
const P1: &str = "00000000000000a1";
const P2: &str = "00000000000000b2";
const P3: &str = "none";

fn external(x: i32) -> WindowRect {
    WindowRect {
        x,
        y: 60,
        width: 390,
        height: 900,
    }
}

/// The external windows (RB-100-63) are kept beside the pop-outs in a map of their own, by
/// project, engine and breakpoint: a Firefox window and a pop-out of one breakpoint, Firefox
/// and Safari of one breakpoint, and two projects never take each other's place.
#[test]
fn external_windows_are_kept_by_project_engine_and_breakpoint() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(STATE_FILE);
    remember_and_save(&path, "mobile", rect(1400, 393)).expect("saved");
    remember_external_and_save(
        &path,
        P1,
        &[
            ("firefox:mobile".to_owned(), external(-1500)),
            ("safari:mobile".to_owned(), external(300)),
            // A minimised window's nonsense is not kept.
            (
                "firefox:tablet".to_owned(),
                WindowRect {
                    x: -32_000,
                    y: -32_000,
                    width: 160,
                    height: 28,
                },
            ),
        ],
    )
    .expect("saved");
    remember_external_and_save(&path, P2, &[("firefox:mobile".to_owned(), external(900))])
        .expect("saved");
    let read = load(&path);
    assert_eq!(read.bounds("mobile"), Some(rect(1400, 393)));
    assert_eq!(
        read.external_rects(P1),
        BTreeMap::from([
            ("firefox:mobile".to_owned(), external(-1500)),
            ("safari:mobile".to_owned(), external(300)),
        ])
    );
    assert_eq!(
        external_windows(&path, P2),
        BTreeMap::from([("firefox:mobile".to_owned(), external(900))])
    );
    assert!(external_windows(&path, P3).is_empty());
    // A file from before holds no external windows: none remembered.
    let older = dir.path().join("older.json");
    std::fs::write(&older, r#"{ "windows": {} }"#).expect("written");
    assert!(external_windows(&older, P1).is_empty());
}

/// Another instance (another project) wrote the file after this one read it: a save merges
/// the one change into what is on disk, so neither its windows nor its pop-outs are lost.
#[test]
fn a_save_keeps_what_another_instance_wrote_meanwhile() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(STATE_FILE);
    warm(&path);
    // The other instance, behind this one's cache.
    let mut other = PopOutState::default();
    other.remember("desktop", rect(100, 1200));
    other.remember_external(&format!("{P2}:firefox:mobile"), external(900));
    save(&path, &other).expect("written by the other instance");
    remember_external_and_save(&path, P1, &[("firefox:mobile".to_owned(), external(-1500))])
        .expect("saved");
    remember_and_save(&path, "tablet", rect(50, 800)).expect("saved");
    let read = load(&path);
    assert_eq!(read.bounds("desktop"), Some(rect(100, 1200)));
    assert_eq!(read.bounds("tablet"), Some(rect(50, 800)));
    assert_eq!(
        read.external_rects(P2),
        BTreeMap::from([("firefox:mobile".to_owned(), external(900))])
    );
    assert_eq!(
        read.external_rects(P1),
        BTreeMap::from([("firefox:mobile".to_owned(), external(-1500))])
    );
}

/// The cap holds over every project together.
#[test]
fn the_external_windows_are_bounded_too() {
    let mut state = PopOutState::default();
    for index in 0..(MAX_EXTERNAL + 3) {
        state.remember_external(&format!("{index:016x}:firefox:mobile"), external(10));
    }
    assert_eq!(state.external.len(), MAX_EXTERNAL);
    assert!(state.windows.is_empty());
}

/// The file could not be parsed when a change was saved (a write of another instance half
/// done, a broken file): the change is merged into what was read before, never into nothing.
#[test]
fn a_broken_file_on_save_keeps_what_was_known() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(STATE_FILE);
    remember_and_save(&path, "desktop", rect(100, 1200)).expect("saved");
    remember_external_and_save(&path, P1, &[("firefox:mobile".to_owned(), external(-1500))])
        .expect("saved");
    std::fs::write(&path, "{ not json").expect("broken");
    remember_and_save(&path, "tablet", rect(50, 800)).expect("saved");
    let read = load(&path);
    assert_eq!(read.bounds("desktop"), Some(rect(100, 1200)));
    assert_eq!(read.bounds("tablet"), Some(rect(50, 800)));
    assert_eq!(
        read.external_rects(P1),
        BTreeMap::from([("firefox:mobile".to_owned(), external(-1500))])
    );
}

/// The file could not be read at all (a scanner holds it, the other instance renames it): the
/// change is not saved over it, and what this instance knew stays known.
#[test]
fn an_unreadable_file_on_save_keeps_what_was_known() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(STATE_FILE);
    remember_and_save(&path, "desktop", rect(100, 1200)).expect("saved");
    // A folder in its place: reading fails, and so does writing.
    std::fs::remove_file(&path).expect("removed");
    std::fs::create_dir(&path).expect("a folder");
    assert!(remember_and_save(&path, "tablet", rect(50, 800)).is_err());
    assert_eq!(remembered(&path, "desktop"), Some(rect(100, 1200)));
    assert_eq!(remembered(&path, "tablet"), Some(rect(50, 800)));
}

/// Entries without a project (an older form of the file) are dropped when it is read: they
/// name no project and would only take room under the cap.
#[test]
fn external_windows_without_a_project_are_dropped_on_load() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(STATE_FILE);
    let bounds = r#"{ "x": 0, "y": 0, "width": 390, "height": 900 }"#;
    let text = format!(
        r#"{{ "external": {{ "mobile": {bounds}, "firefox:mobile": {bounds}, "{P1}:firefox:mobile": {bounds}, "none:safari:phone": {bounds} }} }}"#
    );
    std::fs::write(&path, text).expect("written");
    let read = load(&path);
    assert_eq!(
        read.external.keys().cloned().collect::<Vec<_>>(),
        [
            format!("{P1}:firefox:mobile"),
            "none:safari:phone".to_owned()
        ]
    );
}
