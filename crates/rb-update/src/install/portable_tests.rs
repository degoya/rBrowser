//! The switch and its roll-back from every step: a stop after any rename ends, taken back, in
//! the whole old version, or, finished, in the whole new one - with the data in the profile and
//! in the portable mode.

use std::io::Write as _;

use super::*;
use crate::install::fixture::{EXE, Fixture, NEW};
use crate::sign::hex_sha256;

fn both() -> [Fixture; 2] {
    [Fixture::zip(), Fixture::portable()]
}

#[test]
fn stage_strips_the_version_folder_and_records_the_entries() {
    for mut fixture in both() {
        stage(&mut fixture.journal).expect("stage");
        assert_eq!(fixture.journal.phase, Phase::Staged);
        assert_eq!(
            fixture.journal.entries,
            vec!["LICENSE", "VERSION.txt", "libcef.dll", EXE, "ui"]
        );
        assert_eq!(
            fixture.journal.replaced,
            vec!["VERSION.txt", "libcef.dll", EXE, "ui"]
        );
        // Nothing live changed, and the archive's `data/` and `portable` are never entries.
        fixture.assert_untouched();
        assert_eq!(fixture.read(EXE).as_deref(), Some("old program"));
    }
}

#[test]
fn a_switch_puts_the_new_version_in_place_and_the_old_one_aside() {
    for mut fixture in both() {
        stage(&mut fixture.journal).expect("stage");
        switch(&mut fixture.journal).expect("switch");
        assert_eq!(fixture.journal.phase, Phase::Switched);
        fixture.assert_new();
    }
}

/// A switch stopped after `stop_after` renames: taken back it is the old version, run again it is
/// the new one.
#[test]
fn a_switch_stopped_after_any_rename_is_taken_back_or_finished() {
    let renames = {
        let mut fixture = Fixture::zip();
        stage(&mut fixture.journal).expect("stage");
        fixture.journal.entries.len() + fixture.journal.replaced.len()
    };
    for portable in [false, true] {
        for stop_after in 0..=renames {
            for finish in [false, true] {
                let mut fixture = if portable {
                    Fixture::portable()
                } else {
                    Fixture::zip()
                };
                stage(&mut fixture.journal).expect("stage");
                fixture
                    .journal
                    .advance(Phase::Switching)
                    .expect("switching");
                partial_switch(&fixture.journal, stop_after);
                if finish {
                    switch(&mut fixture.journal).expect("finish");
                    fixture.assert_new();
                } else {
                    roll_back(&fixture.journal).expect("roll back");
                    fixture.assert_old();
                }
            }
        }
    }
}

/// The first `count` renames of a switch, as a stop would leave them.
pub(crate) fn partial_switch(journal: &Journal, count: usize) {
    let install = &journal.plan.install_dir;
    let previous = journal.previous_dir();
    std::fs::create_dir_all(&previous).expect("previous");
    let mut done = 0;
    for name in &journal.entries {
        let live = install.join(name);
        if exists(&live) {
            if done == count {
                return;
            }
            std::fs::rename(&live, previous.join(name)).expect("aside");
            done += 1;
        }
        if done == count {
            return;
        }
        std::fs::rename(journal.staged_dir().join(name), &live).expect("place");
        done += 1;
    }
}

#[test]
fn an_archive_without_the_program_is_refused_and_changes_nothing() {
    let mut fixture = Fixture::zip();
    fixture.journal.plan.executable = "rbrowser-other.exe".to_owned();
    let error = stage(&mut fixture.journal).expect_err("no program");
    assert_eq!(
        error.downcast_ref::<InstallError>().map(|error| error.code),
        Some("update.archive_incomplete")
    );
    assert_eq!(fixture.read(EXE).as_deref(), Some("old program"));
}

#[test]
fn an_archive_that_is_no_zip_is_refused() {
    let mut fixture = Fixture::zip();
    let renamed = fixture.journal.plan.artifact.with_extension("rar");
    std::fs::rename(&fixture.journal.plan.artifact, &renamed).expect("rename");
    fixture.journal.plan.artifact = renamed;
    let error = stage(&mut fixture.journal).expect_err("unknown");
    assert_eq!(
        error.downcast_ref::<InstallError>().map(|error| error.code),
        Some("update.archive_unknown")
    );
}

/// The switch's list of what it keeps names the portable mode as `rb-config` defines it.
#[test]
fn the_kept_names_are_the_portable_modes() {
    assert_eq!(PORTABLE_MARKER, rb_config::PORTABLE_MARKER);
    assert_eq!(PORTABLE_DATA_DIR, rb_config::PORTABLE_DATA_DIR);
    assert!(is_kept("DATA") && is_kept("Portable") && is_kept("install-kind"));
    assert!(!is_kept("rbrowser.exe"));
}

/// An entry a hostile archive adds to version B's files.
enum Hostile {
    /// A file under this name.
    File(String),
    /// A symbolic link under the name, to the target.
    Symlink(String, String),
}

/// Replaces the fixture's artifact by version B's program and `hostile`, its hash and size in
/// the plan: the archive passes the check, so the extraction alone has to hold.
fn hostile_artifact(fixture: &mut Fixture, hostile: &[Hostile]) {
    let folder = format!("rbrowser-{NEW}-windows-x64");
    let file = std::fs::File::create(&fixture.journal.plan.artifact).expect("archive");
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    for (name, text) in [
        (format!("{folder}/{EXE}"), "new program"),
        (format!("{folder}/ui/index.html"), "new ui"),
    ] {
        writer.start_file(name, options).expect("entry");
        writer.write_all(text.as_bytes()).expect("write");
    }
    for entry in hostile {
        match entry {
            Hostile::File(name) => {
                writer.start_file(name.as_str(), options).expect("entry");
                writer.write_all(b"escaped").expect("write");
            }
            Hostile::Symlink(name, target) => writer
                .add_symlink(name.as_str(), target.as_str(), options)
                .expect("symlink"),
        }
    }
    writer.finish().expect("zip");
    let bytes = std::fs::read(&fixture.journal.plan.artifact).expect("artifact");
    fixture.journal.plan.sha256 = hex_sha256(&bytes);
    fixture.journal.plan.size = u64::try_from(bytes.len()).expect("fits");
}

/// Every path below `dir` whose name starts with `escape`; links are listed, never followed.
fn escaped(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            escaped(&path, found);
        }
        if entry.file_name().to_string_lossy().starts_with("escape") {
            found.push(path);
        }
    }
}

/// Stages the entries `hostile` names for the fixture's root and checks the outcome: the
/// staging fails, nothing live changed, and every `escape*` file the extraction wrote lies inside
/// the update's own `.update-*` folders.
fn assert_contained(why: &str, hostile: impl Fn(&Path) -> Vec<Hostile>) {
    let mut fixture = Fixture::zip();
    let entries = hostile(fixture._root.path());
    hostile_artifact(&mut fixture, &entries);
    let outcome = stage(&mut fixture.journal);
    assert!(outcome.is_err(), "{why}: the hostile archive was staged");
    assert_ne!(fixture.journal.phase, Phase::Staged, "{why}");
    assert_eq!(fixture.read(EXE).as_deref(), Some("old program"), "{why}");
    fixture.assert_untouched();
    let mut found = Vec::new();
    escaped(fixture._root.path(), &mut found);
    for path in found {
        let inside = path
            .strip_prefix(&fixture.install)
            .ok()
            .and_then(|rest| rest.components().next())
            .is_some_and(|first| first.as_os_str().to_string_lossy().starts_with(".update-"));
        assert!(inside, "{why}: {} left the staging", path.display());
    }
}

/// Entries that climb out of the target (`..`, in either separator, at the top or nested) fail
/// the extraction even with a valid hash, and nothing lands outside (RB-090-06).
#[test]
fn an_archive_with_parent_entries_fails_and_writes_nothing_outside() {
    let folder = format!("rbrowser-{NEW}-windows-x64");
    for name in [
        "../escape-parent.txt".to_owned(),
        "../../escape-grandparent.txt".to_owned(),
        format!("{folder}/../../escape-nested.txt"),
        "..\\escape-backslash.txt".to_owned(),
        format!("{folder}\\..\\..\\escape-nested-backslash.txt"),
    ] {
        assert_contained(&name, |_| vec![Hostile::File(name.clone())]);
    }
}

/// Absolute names (one into the fixture's own root, beside the installation), drive letters and
/// UNC names: the reader drops the root and keeps the entry inside the target, so nothing is
/// written where the name points, and an archive shaped so fails the staging.
#[test]
fn an_archive_with_absolute_or_drive_entries_writes_nothing_outside_and_fails() {
    assert_contained("absolute", |root| {
        vec![Hostile::File(
            root.join("escape-absolute.txt")
                .to_string_lossy()
                .into_owned(),
        )]
    });
    for name in [
        "C:/escape-drive.txt",
        "C:\\escape-drive-backslash.txt",
        "C:escape-drive-relative.txt",
        "//server/share/escape-unc.txt",
        "\\\\server\\share\\escape-unc-backslash.txt",
    ] {
        assert_contained(name, |_| vec![Hostile::File(name.to_owned())]);
    }
}

/// A link whose target leaves the target folder, absolute or relative, and an entry written
/// through it: the extraction fails and nothing lands where the link points.
#[test]
fn an_archive_with_a_link_out_of_the_target_fails_and_writes_nothing_outside() {
    let folder = format!("rbrowser-{NEW}-windows-x64");
    let through = || Hostile::File(format!("{folder}/link/escape-through-link.txt"));
    assert_contained("an absolute link", |root| {
        vec![
            Hostile::Symlink(
                format!("{folder}/link"),
                root.to_string_lossy().into_owned(),
            ),
            through(),
        ]
    });
    assert_contained("a relative link", |_| {
        vec![
            Hostile::Symlink(format!("{folder}/link"), "../../..".to_owned()),
            through(),
        ]
    });
}
