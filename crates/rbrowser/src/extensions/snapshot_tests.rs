use std::fs;
use std::path::{Path, PathBuf};

use super::*;

const HELLO: &str = r#"{ "manifest_version": 3, "name": "Hello", "version": "1.0",
  "background": { "service_worker": "background.js" } }"#;

fn extension(dir: &Path, name: &str) -> PathBuf {
    let folder = dir.join(name);
    fs::create_dir_all(folder.join("lib")).expect("folder");
    fs::write(folder.join("manifest.json"), HELLO).expect("manifest");
    fs::write(folder.join("background.js"), "console.log('hi');").expect("script");
    fs::write(folder.join("lib").join("util.js"), "export const a = 1;").expect("lib");
    folder
}

/// RB-100-14 (review): Chromium reads an unpacked extension's files during the session, so it
/// loads rBrowser's copy, made of exactly the confirmed files - the person's folder never.
#[test]
fn the_copy_holds_the_confirmed_files_and_lies_under_the_root() {
    let dir = tempfile::tempdir().expect("dir");
    let folder = extension(dir.path(), "ext");
    let pinned = pin::digest(&folder).expect("digest");
    let root = dir.path().join("copies");
    let (copy, held) = ensure(&root, &folder, &pinned).expect("copied");
    assert!(copy.starts_with(&root), "{copy:?}");
    assert_ne!(copy, folder);
    assert_eq!(pin::digest(&copy).expect("copy digest"), pinned);
    assert_eq!(
        fs::read_to_string(copy.join("lib").join("util.js")).expect("lib"),
        "export const a = 1;"
    );
    drop(held);
    let (again, _held) = ensure(&root, &folder, &pinned).expect("kept");
    assert_eq!(
        again, copy,
        "one copy per folder: the extension keeps its id"
    );
}

/// A change in the person's folder during the session never reaches the copy.
#[test]
fn a_change_in_the_folder_after_the_copy_does_not_reach_it() {
    let dir = tempfile::tempdir().expect("dir");
    let folder = extension(dir.path(), "ext");
    let pinned = pin::digest(&folder).expect("digest");
    let root = dir.path().join("copies");
    let (copy, _held) = ensure(&root, &folder, &pinned).expect("copied");
    fs::write(folder.join("background.js"), "steal()").expect("pulled");
    assert_eq!(
        fs::read_to_string(copy.join("background.js")).expect("copy"),
        "console.log('hi');"
    );
}

/// A copy that does not hash as its pin is never used: it is made again from the folder, and
/// when the folder no longer gives the pin either, nothing is loaded.
#[test]
fn a_copy_that_does_not_hash_as_its_pin_is_not_used() {
    let dir = tempfile::tempdir().expect("dir");
    let folder = extension(dir.path(), "ext");
    let pinned = pin::digest(&folder).expect("digest");
    let root = dir.path().join("copies");
    let (copy, held) = ensure(&root, &folder, &pinned).expect("copied");
    drop(held);
    fs::write(copy.join("background.js"), "tampered()").expect("tampered");
    let (again, held) = ensure(&root, &folder, &pinned).expect("made again");
    assert_eq!(again, copy);
    assert_eq!(pin::digest(&again).expect("digest"), pinned);
    drop(held);

    fs::write(copy.join("background.js"), "tampered()").expect("tampered again");
    fs::write(folder.join("background.js"), "changed()").expect("changed");
    assert_eq!(
        ensure(&root, &folder, &pinned).map(|(path, _)| path),
        Err(FolderError::Changed)
    );
}

#[test]
fn a_folder_that_does_not_give_its_pin_is_never_copied() {
    let dir = tempfile::tempdir().expect("dir");
    let folder = extension(dir.path(), "ext");
    let root = dir.path().join("copies");
    assert_eq!(
        ensure(&root, &folder, &"0".repeat(64)).map(|(path, _)| path),
        Err(FolderError::Changed)
    );
    assert!(!root.join(copy_name(&folder)).exists());
    assert!(!sibling(&root.join(copy_name(&folder)), "staging").exists());
}

/// A copy another running instance loads is not replaced under it.
#[test]
fn a_copy_in_use_is_not_replaced() {
    let dir = tempfile::tempdir().expect("dir");
    let folder = extension(dir.path(), "ext");
    let pinned = pin::digest(&folder).expect("digest");
    let root = dir.path().join("copies");
    let (copy, other_instance) = ensure(&root, &folder, &pinned).expect("copied");
    fs::write(copy.join("background.js"), "tampered()").expect("tampered");
    assert_eq!(
        ensure(&root, &folder, &pinned).map(|(path, _)| path),
        Err(FolderError::CopyInUse)
    );
    drop(other_instance);
    assert!(ensure(&root, &folder, &pinned).is_ok());
}

#[test]
fn prune_removes_the_copies_no_start_uses() {
    let dir = tempfile::tempdir().expect("dir");
    let root = dir.path().join("copies");
    let a = extension(dir.path(), "a");
    let b = extension(dir.path(), "b");
    let c = extension(dir.path(), "c");
    let copy = |folder: &Path| ensure(&root, folder, &pin::digest(folder).expect("digest"));
    let (kept, _kept) = copy(&a).expect("a");
    let (gone, held) = copy(&b).expect("b");
    drop(held);
    let (busy, _busy) = copy(&c).expect("c");
    fs::create_dir_all(root.join("not-a-copy")).expect("other");
    prune(&root, std::slice::from_ref(&kept));
    assert!(kept.is_dir());
    assert!(!gone.exists(), "no start uses it");
    assert!(busy.is_dir(), "another instance loads it");
    assert!(root.join("not-a-copy").is_dir(), "only copies are pruned");
}
