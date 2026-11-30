use std::path::Path;

use super::{Copied, Swept, install, place, stage, sweep, write_manifest};
use crate::layout::{Manifest, bridge_dir, copy_path, manifest_path, read_manifest, retired_dir};

fn shipped(dir: &Path, bytes: &[u8]) -> std::path::PathBuf {
    let program = dir.join("app");
    std::fs::create_dir_all(&program).expect("the program folder");
    let path = program.join("rbrowser-mcp");
    std::fs::write(&path, bytes).expect("the shipped bridge");
    path
}

#[test]
fn without_a_shipped_bridge_nothing_is_copied() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    assert_eq!(
        install(&dir.path().join("rbrowser-mcp"), &local, "1").expect("no failure"),
        Copied::NotShipped
    );
    assert!(!bridge_dir(&local).exists(), "no folder made for nothing");
}

#[test]
fn the_first_start_copies_and_the_next_keeps_the_same_bytes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    let shipped = shipped(dir.path(), b"bridge v1");
    assert_eq!(install(&shipped, &local, "1").expect("copied"), Copied::New);
    let copy = copy_path(&local, false);
    assert_eq!(std::fs::read(&copy).expect("the copy"), b"bridge v1");
    assert_eq!(
        install(&shipped, &local, "2").expect("kept"),
        Copied::Unchanged
    );
    assert!(!retired_dir(&local).exists(), "nothing retired");
}

/// A new version replaces the copy; the old one is moved aside first, as a copy that still runs
/// can be renamed on Windows but not overwritten.
#[test]
fn a_new_bridge_moves_the_old_copy_aside() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    let shipped = shipped(dir.path(), b"bridge v1");
    install(&shipped, &local, "1").expect("copied");
    std::fs::write(&shipped, b"bridge v2").expect("the update");
    assert_eq!(
        install(&shipped, &local, "1764300000-7-1").expect("replaced"),
        Copied::Replaced
    );
    assert_eq!(
        std::fs::read(copy_path(&local, false)).expect("the copy"),
        b"bridge v2"
    );
    let retired = retired_dir(&local).join("1764300000-7-1-rbrowser-mcp");
    assert_eq!(std::fs::read(&retired).expect("the old copy"), b"bridge v1");
    let left: Vec<_> = std::fs::read_dir(bridge_dir(&local))
        .expect("the folder")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        left.iter().all(|name| !name.ends_with(".new")),
        "no half copy: {left:?}"
    );
}

/// What is retired goes once it can; what cannot be removed (a copy that still runs) stays for a
/// later start.
#[test]
fn the_sweep_removes_what_it_can_and_keeps_the_rest() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    let retired = retired_dir(&local);
    std::fs::create_dir_all(&retired).expect("the folder");
    std::fs::write(retired.join("1-rbrowser-mcp"), b"old").expect("an old copy");
    // A folder stands for a file that cannot be removed: `remove_file` refuses it.
    std::fs::create_dir_all(retired.join("2-rbrowser-mcp")).expect("a stand-in");
    assert_eq!(
        sweep(&local),
        Swept {
            removed: 1,
            kept: 1
        }
    );
    assert!(!retired.join("1-rbrowser-mcp").exists());
    assert_eq!(sweep(&dir.path().join("none")), Swept::default());
}

#[test]
fn the_manifest_is_written_when_it_changes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    let program = dir
        .path()
        .join(crate::layout::program_file_name(cfg!(windows)));
    let manifest = Manifest::new(&program, None);
    assert!(write_manifest(&local, &manifest).expect("written"));
    assert_eq!(
        read_manifest(&manifest_path(&local)),
        Some(manifest.clone())
    );
    assert!(
        !write_manifest(&local, &manifest).expect("kept"),
        "the same manifest is not written again"
    );
}

/// Two windows starting at once (a login, the first start after an update): each writes its own
/// temporary file, and the one that loses the race leaves the other's finished copy in place.
#[test]
fn two_starts_interleaved_leave_one_whole_copy() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    let shipped = shipped(dir.path(), b"bridge v1");
    install(&shipped, &local, "0").expect("the first copy");
    std::fs::write(&shipped, b"bridge v2").expect("the update");
    // A stages its copy; B starts, stages and places its own before A goes on.
    let a = stage(&shipped, &local, "1-100").expect("A staged");
    let b = stage(&shipped, &local, "1-200").expect("B staged");
    assert_ne!(a, b, "one temporary file per start");
    assert_eq!(
        place(&shipped, &b, &local, "1-200", true).expect("B placed"),
        Copied::Replaced
    );
    // A still thinks the old copy is there; it moves B's aside and puts its own, equal one.
    assert!(place(&shipped, &a, &local, "1-100", true).is_ok());
    let copy = copy_path(&local, false);
    assert_eq!(std::fs::read(&copy).expect("the copy"), b"bridge v2");
    assert!(!a.exists() && !b.exists(), "no temporary file stays");
}

/// The copy vanished between the look and the move aside (another start retired it): no error.
#[test]
fn a_copy_moved_aside_by_another_start_is_no_error() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    let shipped = shipped(dir.path(), b"bridge v2");
    std::fs::create_dir_all(bridge_dir(&local)).expect("the folder");
    let fresh = stage(&shipped, &local, "2-100").expect("staged");
    assert!(place(&shipped, &fresh, &local, "2-100", true).is_ok());
    assert_eq!(
        std::fs::read(copy_path(&local, false)).expect("the copy"),
        b"bridge v2"
    );
}

/// A failed step while the copy in place is already the shipped one counts as unchanged.
#[test]
fn a_lost_race_over_a_current_copy_is_unchanged() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    let shipped = shipped(dir.path(), b"bridge v2");
    install(&shipped, &local, "3").expect("the other start's copy");
    let fresh = bridge_dir(&local).join(".rbrowser-mcp.3-100.new");
    // Nothing was staged under this name: the rename fails, the copy is current.
    assert_eq!(
        place(&shipped, &fresh, &local, "3-100", false).expect("harmless"),
        Copied::Unchanged
    );
}
