use std::cell::Cell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::*;
use crate::cef_runtime::confirm::sha256_of;
use crate::cef_runtime::copy::{Item, Plan, read_marker};
use crate::cef_runtime::test_support::write;

const NAME: &str = "158.0.6-0123abcd-89abcdef";

/// A runtime of two files, a program of one, and their plan.
fn setup(root: &Path) -> Plan {
    write(&root.join("cef/libcef.dll"), "libcef");
    write(&root.join("cef/locales/en-US.pak"), "en");
    write(&root.join("install/rbrowser.exe"), "program");
    Plan {
        runtime: vec![
            Item {
                from: root.join("cef/libcef.dll"),
                to: PathBuf::from("libcef.dll"),
            },
            Item {
                from: root.join("cef/locales/en-US.pak"),
                to: PathBuf::from("locales/en-US.pak"),
            },
        ],
        runtime_into: PathBuf::new(),
        program: vec![Item {
            from: root.join("install/rbrowser.exe"),
            to: PathBuf::from("rbrowser.exe"),
        }],
        exe: PathBuf::from("rbrowser.exe"),
    }
}

/// The digest the person confirmed for `plan`'s runtime as it is now.
fn confirmed(plan: &Plan) -> String {
    digest(&entries(&plan.runtime, &[], &sha256_of).expect("hashed"))
}

fn run(root: &Path, plan: &Plan, digest: &str) -> Result<Synced, SyncError> {
    let target = root.join("cef-runtime").join(NAME);
    let request = Request {
        plan,
        target: &target,
        confirmed: digest,
        program: &root.join("install/rbrowser.exe"),
        source: "C:/cef",
        hash: &sha256_of,
    };
    sync(&request, &|_| Ok(()))
}

#[test]
fn the_digest_names_paths_and_hashes_in_any_order() {
    let entry = |path: &str, sha: &str| Entry {
        path: path.to_owned(),
        len: 1,
        mtime: Some(1),
        sha256: sha.to_owned(),
    };
    let a = [entry("a", "1"), entry("b", "2")];
    let b = [entry("b", "2"), entry("a", "1")];
    assert_eq!(digest(&a), digest(&b));
    assert_ne!(digest(&a), digest(&[entry("a", "1"), entry("b", "3")]));
    assert_ne!(digest(&a), digest(&[entry("a", "1"), entry("c", "2")]));
}

#[test]
fn a_recorded_file_of_the_same_length_and_time_is_not_read_again() {
    let dir = tempfile::tempdir().expect("temp dir");
    let plan = setup(dir.path());
    let first = entries(&plan.runtime, &[], &sha256_of).expect("hashed");
    let reads = Cell::new(0);
    let counting = |path: &Path| {
        reads.set(reads.get() + 1);
        sha256_of(path)
    };
    let again = entries(&plan.runtime, &first, &counting).expect("hashed");
    assert_eq!(again, first);
    assert_eq!(reads.get(), 0);
    write(&dir.path().join("cef/libcef.dll"), "libcef, rebuilt");
    let changed = entries(&plan.runtime, &first, &counting).expect("hashed");
    assert_eq!(reads.get(), 1);
    assert_ne!(digest(&changed), digest(&first));
}

#[test]
fn a_copy_is_made_once_and_then_up_to_date_by_its_source() {
    let dir = tempfile::tempdir().expect("temp dir");
    let plan = setup(dir.path());
    let digest = confirmed(&plan);
    let synced = run(dir.path(), &plan, &digest).expect("made");
    assert_eq!(synced.copied, 3);
    let target = dir.path().join("cef-runtime").join(NAME);
    assert_eq!(synced.exe, target.join("rbrowser.exe"));
    assert_eq!(
        fs::read_to_string(target.join("locales/en-US.pak")).expect("copied"),
        "en"
    );
    assert!(read_marker(&target).is_some());
    assert!(read_state(&target).is_some());
    assert!(!sibling(&target, "staging").exists());
    // Signing changes the copy, never its source: still up to date.
    write(&target.join("libcef.dll"), "libcef, signed");
    assert_eq!(run(dir.path(), &plan, &digest).expect("current").copied, 0);
}

#[test]
fn a_changed_program_makes_the_copy_new() {
    let dir = tempfile::tempdir().expect("temp dir");
    let plan = setup(dir.path());
    let digest = confirmed(&plan);
    run(dir.path(), &plan, &digest).expect("made");
    write(
        &dir.path().join("install/rbrowser.exe"),
        "program, version 2",
    );
    assert_eq!(run(dir.path(), &plan, &digest).expect("renewed").copied, 3);
    let target = dir.path().join("cef-runtime").join(NAME);
    assert_eq!(
        fs::read_to_string(target.join("rbrowser.exe")).expect("copied"),
        "program, version 2"
    );
}

#[test]
fn a_runtime_that_is_not_the_confirmed_one_is_never_copied() {
    let dir = tempfile::tempdir().expect("temp dir");
    let plan = setup(dir.path());
    let digest = confirmed(&plan);
    write(&dir.path().join("cef/libcef.dll"), "planted");
    assert!(matches!(
        run(dir.path(), &plan, &digest),
        Err(SyncError::Changed)
    ));
    assert!(!dir.path().join("cef-runtime").join(NAME).exists());
}

#[test]
fn a_copy_that_does_not_hash_as_its_manifest_never_takes_the_place() {
    let dir = tempfile::tempdir().expect("temp dir");
    let plan = setup(dir.path());
    let digest = confirmed(&plan);
    let target = dir.path().join("cef-runtime").join(NAME);
    // Every copy hashes otherwise than its source: changed while it was copied.
    let lying = |path: &Path| {
        if path.starts_with(dir.path().join("cef-runtime")) {
            Ok("0".repeat(64))
        } else {
            sha256_of(path)
        }
    };
    let request = Request {
        plan: &plan,
        target: &target,
        confirmed: &digest,
        program: &dir.path().join("install/rbrowser.exe"),
        source: "C:/cef",
        hash: &lying,
    };
    assert!(matches!(
        sync(&request, &|_| Ok(())),
        Err(SyncError::Changed)
    ));
    assert!(!target.exists());
    assert!(!sibling(&target, "staging").exists());
}

#[test]
fn a_copy_a_running_rbrowser_holds_is_not_replaced() {
    let dir = tempfile::tempdir().expect("temp dir");
    let plan = setup(dir.path());
    let digest = confirmed(&plan);
    run(dir.path(), &plan, &digest).expect("made");
    let target = dir.path().join("cef-runtime").join(NAME);
    let running = lock_file(&sibling(&target, "run")).expect("lock file");
    running.lock_shared().expect("shared");
    write(
        &dir.path().join("install/rbrowser.exe"),
        "program, version 2",
    );
    assert!(matches!(
        run(dir.path(), &plan, &digest),
        Err(SyncError::InUse)
    ));
    assert_eq!(
        fs::read_to_string(target.join("rbrowser.exe")).expect("kept"),
        "program"
    );
}

#[test]
fn a_failed_finish_leaves_the_old_copy() {
    let dir = tempfile::tempdir().expect("temp dir");
    let plan = setup(dir.path());
    let digest = confirmed(&plan);
    run(dir.path(), &plan, &digest).expect("made");
    write(
        &dir.path().join("install/rbrowser.exe"),
        "program, version 2",
    );
    let target = dir.path().join("cef-runtime").join(NAME);
    let request = Request {
        plan: &plan,
        target: &target,
        confirmed: &digest,
        program: &dir.path().join("install/rbrowser.exe"),
        source: "C:/cef",
        hash: &sha256_of,
    };
    let failed = sync(&request, &|_| Err(io::Error::other("codesign failed")));
    assert!(matches!(failed, Err(SyncError::Io(_))));
    assert_eq!(
        fs::read_to_string(target.join("rbrowser.exe")).expect("kept"),
        "program"
    );
    assert!(!sibling(&target, "staging").exists());
}

#[test]
fn older_copies_of_the_installation_go_when_nothing_runs_from_them() {
    let dir = tempfile::tempdir().expect("temp dir");
    let base = dir.path().join("cef-runtime");
    let target = base.join(NAME);
    let older = base.join("158.0.6-ffff0000-89abcdef");
    let held = base.join("158.0.6-eeee0000-89abcdef");
    let other_install = base.join("158.0.6-ffff0000-11111111");
    let leftover = base.join("158.0.6-dddd0000-89abcdef.old-12");
    for folder in [&target, &older, &held, &other_install, &leftover] {
        write(&folder.join("libcef.dll"), "x");
    }
    let running = lock_file(&sibling(&held, "run")).expect("lock file");
    running.lock_shared().expect("shared");
    cleanup(&base, &target);
    assert!(target.exists());
    assert!(!older.exists());
    assert!(held.exists(), "a running copy stays");
    assert!(other_install.exists(), "another installation's copy stays");
    assert!(!leftover.exists());
}

#[test]
fn a_folder_names_its_copy_and_installation() {
    assert_eq!(install_of("158.0.6-ab12cd34-0f1e2d3c"), Some("0f1e2d3c"));
    assert_eq!(
        install_of("158.0.6-ab12cd34-0f1e2d3c.old-5"),
        Some("0f1e2d3c")
    );
    assert_eq!(install_of("confirmed.json"), None);
    assert_eq!(copy_name("a-b-c.staging"), "a-b-c");
    assert_eq!(copy_name("a-b-c.old-17"), "a-b-c");
    assert_eq!(copy_name("a-b-c"), "a-b-c");
}
