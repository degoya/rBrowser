use std::fs;
use std::path::{Path, PathBuf};

use rb_config::UnpackedExtension;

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

fn entry(path: &Path) -> UnpackedExtension {
    UnpackedExtension {
        path: path.to_string_lossy().into_owned(),
        enabled: true,
    }
}

#[test]
fn the_digest_is_stable_and_names_every_file_by_path_and_content() {
    let dir = tempfile::tempdir().expect("dir");
    let a = extension(dir.path(), "a");
    let b = extension(dir.path(), "b");
    let first = digest(&a).expect("digest");
    assert_eq!(first.len(), 64);
    assert_eq!(digest(&a).expect("again"), first);
    assert_eq!(
        digest(&b).expect("b"),
        first,
        "the same files elsewhere are the same extension"
    );
    fs::rename(a.join("lib").join("util.js"), a.join("util.js")).expect("move");
    assert_ne!(digest(&a).expect("moved"), first, "a moved file counts");
}

/// RB-100-14: the regression - a file that changes after the person added the folder stops it
/// loading until they add it again; an unchanged folder verifies.
#[test]
fn a_changed_added_or_removed_file_fails_verification() {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join(FILE_NAME);
    let folder = extension(dir.path(), "ext");
    pin_in(&file, &folder).expect("pinned");
    let pins = Pins::read(&file);
    assert_eq!(verify(&folder, &pins), Ok(()), "unchanged: loads");

    fs::write(
        folder.join("background.js"),
        "fetch('https://x.test/?' + 1);",
    )
    .expect("edit");
    assert_eq!(verify(&folder, &pins), Err(FolderError::Changed));
    pin_in(&file, &folder).expect("confirmed again");
    let pins = Pins::read(&file);
    assert_eq!(verify(&folder, &pins), Ok(()), "added again: loads");

    fs::write(folder.join("lib").join("new.js"), "1").expect("new file");
    assert_eq!(verify(&folder, &pins), Err(FolderError::Changed));
    fs::remove_file(folder.join("lib").join("new.js")).expect("gone again");
    assert_eq!(verify(&folder, &pins), Ok(()));
    fs::remove_file(folder.join("lib").join("util.js")).expect("removed");
    assert_eq!(verify(&folder, &pins), Err(FolderError::Changed));
}

#[test]
fn a_folder_without_a_pin_is_unconfirmed_and_not_hashed() {
    let dir = tempfile::tempdir().expect("dir");
    let folder = extension(dir.path(), "ext");
    assert_eq!(
        verify(&folder, &Pins::default()),
        Err(FolderError::Unconfirmed)
    );
    assert!(FolderError::Unconfirmed.asks_again());
    assert!(FolderError::Changed.asks_again());
    assert!(!FolderError::Missing.asks_again());
}

/// RB-100-14: a link inside the folder - out of it or not - is refused, at the add and at the
/// start alike.
#[cfg(unix)]
#[test]
fn a_link_in_the_folder_is_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let outside = dir.path().join("secret.js");
    fs::write(&outside, "steal()").expect("outside");
    let folder = extension(dir.path(), "ext");
    let file = dir.path().join(FILE_NAME);
    pin_in(&file, &folder).expect("pinned without a link");
    std::os::unix::fs::symlink(&outside, folder.join("lib").join("x.js")).expect("link");
    assert_eq!(
        digest(&folder),
        Err(FolderError::Link("lib/x.js".to_owned()))
    );
    assert_eq!(
        verify(&folder, &Pins::read(&file)),
        Err(FolderError::Link("lib/x.js".to_owned()))
    );
    assert!(pin_in(&file, &folder).is_err(), "never pinned with a link");

    let other = extension(dir.path(), "other");
    std::os::unix::fs::symlink(dir.path(), other.join("up")).expect("folder link");
    assert_eq!(digest(&other), Err(FolderError::Link("up".to_owned())));
}

#[test]
fn a_folder_beyond_the_limits_is_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let folder = extension(dir.path(), "ext");
    // manifest.json, background.js, lib, lib/util.js: four entries, well under 1 KiB.
    let fits = Limits {
        entries: 4,
        bytes: 1024,
    };
    assert!(digest_within(&folder, fits).is_ok());
    assert_eq!(
        digest_within(&folder, Limits { entries: 3, ..fits }),
        Err(FolderError::FolderTooLarge)
    );
    assert_eq!(
        digest_within(&folder, Limits { bytes: 16, ..fits }),
        Err(FolderError::FolderTooLarge)
    );
    const { assert!(Limits::DEFAULT.entries >= 1000 && Limits::DEFAULT.bytes >= 16 * 1024 * 1024) };
}

#[test]
fn pins_are_kept_by_folder_letter_case_aside_and_a_broken_file_pins_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("sub").join(FILE_NAME);
    let mut pins = Pins::default();
    pins.set(Path::new("C:\\Ext\\A\\"), "ab".repeat(32));
    assert_eq!(
        pins.get(Path::new("c:\\ext\\a")),
        Some("ab".repeat(32).as_str())
    );
    pins.write(&file).expect("written, its folder made");
    assert_eq!(Pins::read(&file), pins);
    assert!(pins.remove(Path::new("C:\\EXT\\A")));
    assert_eq!(pins.get(Path::new("C:\\Ext\\A")), None);

    fs::write(&file, "{ not json").expect("broken");
    assert_eq!(Pins::read(&file), Pins::default());
    assert_eq!(Pins::read(&dir.path().join("none.json")), Pins::default());
}

/// The person's own write of the list (the settings window): a folder new in it is pinned as
/// it is now, one taken out is forgotten, one that stayed keeps its pin - re-enabling a changed
/// folder confirms nothing.
#[test]
fn a_list_change_pins_new_folders_and_forgets_removed_ones() {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join(FILE_NAME);
    let kept = extension(dir.path(), "kept");
    let added = extension(dir.path(), "added");
    let removed = extension(dir.path(), "removed");
    pin_in(&file, &kept).expect("kept");
    pin_in(&file, &removed).expect("removed");
    fs::write(kept.join("background.js"), "changed()").expect("changed");

    let failed = list_changed_in(
        &file,
        &[entry(&kept), entry(&removed)],
        &[entry(&kept), entry(&added)],
    );
    assert!(failed.is_empty(), "{failed:?}");
    let pins = Pins::read(&file);
    assert_eq!(verify(&added, &pins), Ok(()));
    assert_eq!(pins.get(&removed), None);
    assert_eq!(
        verify(&kept, &pins),
        Err(FolderError::Changed),
        "a folder that stayed in the list is not confirmed by the write"
    );

    let gone = dir.path().join("gone");
    let failed = list_changed_in(&file, &[], &[entry(&gone)]);
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].1, FolderError::Missing);
    assert!(
        list_changed_in(&file, &[], &[entry(Path::new(""))]).is_empty(),
        "a row without its folder yet is no failure"
    );
}

#[test]
fn a_pin_marks_the_folder_confirmed_for_this_run() {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join(FILE_NAME);
    let folder = extension(dir.path(), "ext");
    assert!(!confirmed_since_start(&folder));
    pin_in(&file, &folder).expect("pinned");
    assert!(confirmed_since_start(&folder));
}
