use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};

use super::*;

const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const MANIFEST: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const FOLDER: &str = r"C:\cef\build";
const COPY: &str = r"C:\local\cef-runtime\158.0.6-11111111-89abcdef\rbrowser.exe";

/// The start's effects as a test sets them, counting the checks and copies.
struct Fake {
    check: Result<(), Problem>,
    confirmed: Option<Confirmation>,
    sync: fn() -> Result<(), SyncError>,
    checked: Cell<usize>,
    synced: Cell<usize>,
}

impl Fake {
    fn passing() -> Self {
        Self {
            check: Ok(()),
            confirmed: Some(Confirmation::new(FOLDER, SHA, MANIFEST)),
            sync: || Ok(()),
            checked: Cell::new(0),
            synced: Cell::new(0),
        }
    }
}

impl Effects for Fake {
    fn check(&self, root: &Path) -> Result<Distribution, Problem> {
        self.checked.set(self.checked.get() + 1);
        self.check.clone().map(|()| Distribution {
            root: root.to_path_buf(),
            version: "158.0.6".to_owned(),
            dirs: vec![root.to_path_buf()],
            library: root.join("libcef.dll"),
            framework: None,
        })
    }

    fn confirmation(&self) -> Option<Confirmation> {
        self.confirmed.clone()
    }

    fn sync(&self, _distribution: &Distribution, manifest: &str) -> Result<PathBuf, SyncError> {
        assert_eq!(manifest, MANIFEST, "the confirmed manifest");
        self.synced.set(self.synced.get() + 1);
        (self.sync)().map(|()| PathBuf::from(COPY))
    }
}

fn start(setting: &str) -> Start<'_> {
    Start {
        setting,
        supported: true,
        in_copy: false,
        below_base: false,
        relaunched: false,
    }
}

fn reason_of(decision: Decision) -> Reason {
    match decision {
        Decision::Fallback(fallback) => {
            assert_eq!(fallback.path, FOLDER);
            fallback.reason
        }
        other => panic!("no fallback: {other:?}"),
    }
}

#[test]
fn a_confirmed_valid_runtime_is_copied_and_started() {
    let fake = Fake::passing();
    assert_eq!(
        decide(start(FOLDER), &fake),
        Decision::Relaunch {
            exe: PathBuf::from(COPY),
            source: FOLDER.to_owned(),
        }
    );
    assert_eq!(fake.synced.get(), 1);
}

#[test]
fn the_copy_runs_on_and_never_starts_another() {
    let fake = Fake::passing();
    let in_copy = Start {
        in_copy: true,
        ..start(FOLDER)
    };
    assert_eq!(decide(in_copy, &fake), Decision::InCopy);
    assert_eq!(fake.synced.get(), 0);
}

#[test]
fn a_program_below_a_copy_folder_or_started_by_a_relaunch_never_copies() {
    let fake = Fake::passing();
    let stray = Start {
        below_base: true,
        ..start(FOLDER)
    };
    assert_eq!(reason_of(decide(stray, &fake)), Reason::Stray);
    let relaunched = Start {
        relaunched: true,
        ..start(FOLDER)
    };
    assert_eq!(reason_of(decide(relaunched, &fake)), Reason::Loop);
    assert_eq!(fake.synced.get() + fake.checked.get(), 0);
}

#[test]
fn an_empty_setting_runs_the_bundled_runtime_and_another_program_says_why() {
    let fake = Fake::passing();
    assert_eq!(decide(start(""), &fake), Decision::Bundled);
    assert_eq!(decide(start("   "), &fake), Decision::Bundled);
    let unsupported = Start {
        supported: false,
        ..start(FOLDER)
    };
    assert_eq!(reason_of(decide(unsupported, &fake)), Reason::Unavailable);
    assert_eq!(fake.synced.get(), 0);
}

#[test]
fn another_version_falls_back_and_names_it() {
    let fake = Fake {
        check: Err(Problem::Version {
            found: "157.0.1".to_owned(),
        }),
        ..Fake::passing()
    };
    assert_eq!(
        reason_of(decide(start(FOLDER), &fake)),
        Reason::Check(Problem::Version {
            found: "157.0.1".to_owned()
        })
    );
    assert_eq!(fake.synced.get(), 0, "nothing is copied");
}

#[test]
fn an_unconfirmed_folder_is_never_hashed_or_copied() {
    let unconfirmed = Fake {
        confirmed: None,
        ..Fake::passing()
    };
    assert_eq!(
        reason_of(decide(start(FOLDER), &unconfirmed)),
        Reason::Unconfirmed
    );
    let elsewhere = Fake {
        confirmed: Some(Confirmation::new(r"C:\cef\other", SHA, MANIFEST)),
        ..Fake::passing()
    };
    assert_eq!(
        reason_of(decide(start(FOLDER), &elsewhere)),
        Reason::Unconfirmed
    );
    assert_eq!(unconfirmed.synced.get() + elsewhere.synced.get(), 0);
}

#[test]
fn a_changed_runtime_a_held_copy_or_a_failed_copy_falls_back() {
    let changed = Fake {
        sync: || Err(SyncError::Changed),
        ..Fake::passing()
    };
    assert_eq!(
        reason_of(decide(start(FOLDER), &changed)),
        Reason::Unconfirmed
    );
    let held = Fake {
        sync: || Err(SyncError::InUse),
        ..Fake::passing()
    };
    assert_eq!(reason_of(decide(start(FOLDER), &held)), Reason::InUse);
    let full = Fake {
        sync: || Err(SyncError::Io(io::Error::other("disk full"))),
        ..Fake::passing()
    };
    assert_eq!(
        reason_of(decide(start(FOLDER), &full)),
        Reason::Copy("disk full".to_owned())
    );
}
