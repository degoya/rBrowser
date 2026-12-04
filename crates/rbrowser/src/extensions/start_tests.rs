use std::fs;
use std::path::Path;

use rb_config::{ChromiumExtensionSettings, UnpackedExtension};

use super::super::pin::{FILE_NAME, Pins, pin_in};
use super::*;

const HELLO: &str = r#"{ "manifest_version": 3, "name": "Hello", "version": "1.0" }"#;

fn extension(dir: &Path, name: &str) -> String {
    let folder = dir.join(name);
    fs::create_dir_all(&folder).expect("folder");
    fs::write(folder.join("manifest.json"), HELLO).expect("manifest");
    folder.to_string_lossy().into_owned()
}

fn entry(path: &str, enabled: bool) -> UnpackedExtension {
    UnpackedExtension {
        path: path.to_owned(),
        enabled,
    }
}

/// The pins of `folders`, each confirmed as it is now.
fn pinned(folders: &[&str]) -> Pins {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join(FILE_NAME);
    for folder in folders {
        pin_in(&file, Path::new(folder)).expect("pinned");
    }
    Pins::read(&file)
}

fn settings(entries: Vec<UnpackedExtension>) -> ChromiumExtensionSettings {
    ChromiumExtensionSettings {
        unpacked: entries,
        ..ChromiumExtensionSettings::default()
    }
}

#[test]
fn the_valid_switched_on_folders_load_and_the_rest_is_named() {
    let dir = tempfile::tempdir().expect("dir");
    let a = extension(dir.path(), "a");
    let b = extension(dir.path(), "b");
    let off = extension(dir.path(), "off");
    let gone = dir.path().join("gone").to_string_lossy().into_owned();
    let plan = plan(
        &settings(vec![
            entry(&a, true),
            entry(&off, false),
            entry(&gone, true),
            entry(&b, true),
        ]),
        &pinned(&[&a, &b, &off]),
    );
    assert_eq!(plan.loaded_paths(), [a.as_str(), b.as_str()]);
    assert_eq!(plan.skipped.len(), 1);
    assert_eq!(plan.skipped[0].path, gone);
    assert_eq!(plan.skipped[0].error, FolderError::Missing);
}

#[test]
fn a_folder_named_twice_loads_once() {
    let dir = tempfile::tempdir().expect("dir");
    let a = extension(dir.path(), "a");
    let pins = pinned(&[&a]);
    let plan = plan(
        &settings(vec![
            entry(&a, true),
            entry(&a.to_uppercase(), true),
            entry(&a, true),
        ]),
        &pins,
    );
    assert_eq!(plan.loaded.len(), 1, "{plan:?}");
}

#[test]
fn the_switch_names_every_loaded_folder_and_nothing_loads_none() {
    let dir = tempfile::tempdir().expect("dir");
    let a = extension(dir.path(), "a");
    let b = extension(dir.path(), "b");
    let pins = pinned(&[&a, &b]);
    let both = plan(&settings(vec![entry(&a, true), entry(&b, true)]), &pins);
    assert_eq!(
        switches(&both),
        [(LOAD_SWITCH.to_owned(), Some(format!("{a},{b}")))]
    );
    assert!(switches(&plan(&settings(Vec::new()), &pins)).is_empty());
}

#[test]
fn switched_off_extensions_load_nothing_and_check_no_folder() {
    let mut off = settings(vec![entry("/nowhere", true)]);
    off.enabled = false;
    let plan = plan(&off, &Pins::default());
    assert!(plan.loaded.is_empty());
    assert!(plan.skipped.is_empty(), "nothing is checked while off");
    assert!(switches(&plan).is_empty());
}

#[test]
fn a_restart_is_needed_when_the_folders_to_load_differ_from_the_started_ones() {
    let dir = tempfile::tempdir().expect("dir");
    let a = extension(dir.path(), "a");
    let b = extension(dir.path(), "b");
    let pins = pinned(&[&a, &b]);
    let started = plan(&settings(vec![entry(&a, true)]), &pins);
    assert!(!needs_restart(
        &started,
        &plan(&settings(vec![entry(&a, true)]), &pins)
    ));
    assert!(needs_restart(
        &started,
        &plan(&settings(vec![entry(&a, true), entry(&b, true)]), &pins)
    ));
    assert!(needs_restart(&started, &plan(&settings(vec![]), &pins)));
}

/// RB-080-23: an installed Web Store extension loads after the person's folders; none while
/// the extensions are off.
#[test]
fn the_installed_web_store_extensions_load_too() {
    let dir = tempfile::tempdir().expect("dir");
    let a = extension(dir.path(), "a");
    let store = super::super::store::ExtensionStore::new(dir.path().join("store"));
    let id = "b".repeat(32);
    let folder = store.root().join(&id).join("1.0");
    fs::create_dir_all(&folder).expect("folder");
    fs::write(folder.join("manifest.json"), HELLO).expect("manifest");
    fs::write(
        store.root().join(&id).join(super::super::store::POINTER),
        r#"{"version":"1.0"}"#,
    )
    .expect("pointer");
    let pins = pinned(&[&a]);
    let plan = plan_with_store(&settings(vec![entry(&a, true)]), Some(&store), &pins);
    assert_eq!(plan.loaded.len(), 2);
    assert_eq!(plan.loaded[1].folder, folder);
    assert_eq!(plan.web_store.len(), 1);
    assert_eq!(plan.web_store[0].id, id);
    assert!(
        switches(&plan)[0]
            .1
            .as_deref()
            .expect("paths")
            .contains("store")
    );
    let off = ChromiumExtensionSettings {
        enabled: false,
        ..settings(vec![entry(&a, true)])
    };
    let plan = plan_with_store(&off, Some(&store), &pins);
    assert!(plan.loaded.is_empty());
    assert!(plan.web_store.is_empty());
    assert!(needs_restart(
        &plan,
        &plan_with_store(&settings(vec![]), Some(&store), &pins)
    ));
}

/// RB-100-14: the regression - a folder whose files changed since the person added it is not
/// loaded and waits for their word again; an unchanged one loads; one never confirmed neither.
/// A Web Store extension is rBrowser's own signed copy and needs no pin.
#[test]
fn a_changed_or_unconfirmed_folder_is_not_loaded_and_asks_again() {
    let dir = tempfile::tempdir().expect("dir");
    let same = extension(dir.path(), "same");
    let changed = extension(dir.path(), "changed");
    let never = extension(dir.path(), "never");
    let pins = pinned(&[&same, &changed]);
    fs::write(
        Path::new(&changed).join("manifest.json"),
        r#"{ "manifest_version": 3, "name": "Hello", "version": "1.0",
             "host_permissions": ["<all_urls>"] }"#,
    )
    .expect("more rights");
    let plan = plan(
        &settings(vec![
            entry(&same, true),
            entry(&changed, true),
            entry(&never, true),
        ]),
        &pins,
    );
    assert_eq!(plan.loaded_paths(), [same.as_str()]);
    assert_eq!(plan.skipped.len(), 2, "{plan:?}");
    assert_eq!(plan.skipped[0].path, changed);
    assert_eq!(plan.skipped[0].error, FolderError::Changed);
    assert_eq!(plan.skipped[1].path, never);
    assert_eq!(plan.skipped[1].error, FolderError::Unconfirmed);
    assert!(
        !switches(&plan)[0]
            .1
            .as_deref()
            .expect("paths")
            .contains("changed")
    );

    let not_since = |_: &Path| false;
    assert!(asks_again(&plan, Path::new(&changed), not_since));
    assert!(asks_again(
        &plan,
        Path::new(&never.to_uppercase()),
        not_since
    ));
    assert!(!asks_again(&plan, Path::new(&same), not_since));
    assert!(
        !asks_again(&plan, Path::new(&changed), |_| true),
        "confirmed since the start: no second question"
    );
    let gone = dir.path().join("gone").to_string_lossy().into_owned();
    let missing = plan_with_store(&settings(vec![entry(&gone, true)]), None, &pins);
    assert!(
        !asks_again(&missing, Path::new(&gone), not_since),
        "a missing folder is no question"
    );
}

/// RB-100-14 (review): Chromium reads an unpacked extension's files during the whole session,
/// so the switch names rBrowser's copy of each confirmed folder, never the folder; the plan
/// still names the folder for the status. Without a place for the copies nothing of the
/// person's loads.
#[test]
fn the_switch_names_the_copy_of_a_confirmed_folder_not_the_folder() {
    let dir = tempfile::tempdir().expect("dir");
    let a = extension(dir.path(), "a");
    let pins = pinned(&[&a]);
    let root = dir.path().join("copies");
    let list = settings(vec![entry(&a, true)]);
    let (copied, held) = with_copies(plan(&list, &pins), Some(&root), &pins);
    assert_eq!(copied.loaded_paths(), [a.as_str()]);
    assert_eq!(copied.load_from.len(), 1);
    let copy = &copied.load_from[0];
    assert!(copy.starts_with(&root), "{copy:?}");
    assert_eq!(
        switches(&copied),
        [(
            LOAD_SWITCH.to_owned(),
            Some(copy.to_string_lossy().into_owned())
        )]
    );
    assert_eq!(
        fs::read_to_string(copy.join("manifest.json")).expect("copied manifest"),
        HELLO
    );
    drop(held);

    let (nowhere, held) = with_copies(plan(&list, &pins), None, &pins);
    assert!(held.is_empty());
    assert!(nowhere.loaded.is_empty());
    assert!(switches(&nowhere).is_empty());
    assert_eq!(nowhere.skipped[0].error.code(), "extensions.copy_failed");
}
