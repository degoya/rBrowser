//! rBrowser's copies of the person's unpacked extension folders (RB-100-14, review of wave
//! 100-sec100): Chromium reads an unpacked extension's files during the whole session - the
//! Manifest V3 service worker each time it starts again, a popup or options page each time it
//! opens - so a pin checked at the start alone would let a `git pull` run changed code later.
//! Chromium is therefore handed a copy below rBrowser's local folder
//! (`extension-copies/<16 hex of the folder's path>/`), never the person's folder.
//!
//! The copy is made the way the own CEF runtime's is (RB-100-11, `cef_runtime::sync`): whole in
//! `<copy>.staging`, each copied file hashed, the copy's digest held to the pin, then renamed into
//! place; the old copy renamed away first and removed. An existing copy is used only while it
//! hashes as its pin; otherwise it is made again. A copy that another running instance loads
//! (`<copy>.run`, held shared for the instance's life) is never replaced under it, and
//! `<copy>.lock` keeps two starts apart. One copy per folder, not per digest: an unpacked
//! extension's id follows its path, so the extension keeps its id and storage across versions.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};

use super::folder::FolderError;
use super::pin::{self, Limits, Pins};
use crate::cef_runtime::confirm::sha256_of;
use crate::cef_runtime::sync::{Entry, digest, lock_file, sibling};

/// The folder of the copies in rBrowser's local folder.
pub const DIR_NAME: &str = "extension-copies";
/// Hex digits of a copy's folder name.
const NAME_LEN: usize = 16;

/// `<local>/extension-copies` (`None` without a local folder).
pub fn default_root() -> Option<PathBuf> {
    rb_config::local_dir().map(|dir| dir.join(DIR_NAME))
}

/// The name of `folder`'s copy: 16 hex digits of the SHA-256 of its path (letter case aside).
pub fn copy_name(folder: &Path) -> String {
    let hash = rb_util::hex(Sha256::digest(Pins::key(folder).as_bytes()).as_slice());
    hash.chars().take(NAME_LEN).collect()
}

fn failed(error: io::Error) -> FolderError {
    FolderError::CopyFailed(error.to_string())
}

/// The copy of `folder` under `root` holding exactly the files the person confirmed
/// (`pinned`), made or made again when needed, with the lock that keeps it while this instance
/// runs (hold it as long as Chromium may read the copy).
///
/// # Errors
///
/// [`FolderError::Changed`] (the folder no longer gives the pin), [`FolderError::CopyInUse`],
/// [`FolderError::CopyFailed`], or why the folder cannot be read.
pub fn ensure(root: &Path, folder: &Path, pinned: &str) -> Result<(PathBuf, File), FolderError> {
    fs::create_dir_all(root).map_err(failed)?;
    let target = root.join(copy_name(folder));
    let guard = lock_file(&sibling(&target, "lock")).map_err(failed)?;
    guard.lock().map_err(failed)?;
    let run = lock_file(&sibling(&target, "run")).map_err(failed)?;
    let current =
        target.is_dir() && pin::digest(&target).is_ok_and(|now| now.eq_ignore_ascii_case(pinned));
    if !current {
        let replaces = target.exists();
        if replaces {
            match run.try_lock() {
                Ok(()) => {}
                Err(fs::TryLockError::WouldBlock) => return Err(FolderError::CopyInUse),
                Err(fs::TryLockError::Error(error)) => return Err(failed(error)),
            }
        }
        let staging = sibling(&target, "staging");
        if let Err(error) = stage(folder, &staging, pinned).and_then(|()| swap(&target, &staging)) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
        if replaces {
            run.unlock().map_err(failed)?;
        }
    }
    run.lock_shared().map_err(failed)?;
    drop(guard);
    Ok((target, run))
}

/// Copies every file of `folder` into `staging`, each copy hashed: the copies' digest must be
/// `pinned`, whatever the folder held while it was read.
fn stage(folder: &Path, staging: &Path, pinned: &str) -> Result<(), FolderError> {
    if staging.exists() {
        fs::remove_dir_all(staging).map_err(failed)?;
    }
    fs::create_dir_all(staging).map_err(failed)?;
    let mut entries = Vec::new();
    for file in pin::files_within(folder, Limits::DEFAULT)? {
        // The relative path is made of the names `read_dir` gave: no `..`, no root.
        let to = file
            .relative
            .split('/')
            .fold(staging.to_path_buf(), |path, part| path.join(part));
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        fs::copy(&file.path, &to).map_err(failed)?;
        entries.push(Entry {
            sha256: sha256_of(&to).map_err(failed)?,
            path: file.relative,
            len: file.len,
            mtime: None,
        });
    }
    if digest(&entries).eq_ignore_ascii_case(pinned) {
        Ok(())
    } else {
        Err(FolderError::Changed)
    }
}

/// Puts `staging` in the place of `target`: the old copy renamed away first, then removed.
fn swap(target: &Path, staging: &Path) -> Result<(), FolderError> {
    let old = sibling(target, "old");
    if old.exists() {
        fs::remove_dir_all(&old).map_err(failed)?;
    }
    if target.exists() {
        fs::rename(target, &old).map_err(failed)?;
    }
    if let Err(error) = fs::rename(staging, target) {
        if old.exists() {
            let _ = fs::rename(&old, target);
        }
        return Err(failed(error));
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

/// Removes the copies under `root` that are not in `keep` and that no running instance loads,
/// with what an interrupted copy left beside them; anything else in `root` stays.
pub fn prune(root: &Path, keep: &[PathBuf]) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_copy = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                name.len() == NAME_LEN && name.bytes().all(|byte| byte.is_ascii_hexdigit())
            });
        if !is_copy || !path.is_dir() || keep.contains(&path) {
            continue;
        }
        let Ok(guard) = lock_file(&sibling(&path, "lock")) else {
            continue;
        };
        if guard.try_lock().is_err() {
            continue;
        }
        let Ok(run) = lock_file(&sibling(&path, "run")) else {
            continue;
        };
        if run.try_lock().is_err() {
            continue;
        }
        for dir in [
            path.clone(),
            sibling(&path, "staging"),
            sibling(&path, "old"),
        ] {
            if dir.exists()
                && let Err(error) = fs::remove_dir_all(&dir)
            {
                tracing::debug!(%error, dir = %dir.display(), "an extension copy stays");
            }
        }
    }
}

#[cfg(test)]
#[path = "snapshot_tests.rs"]
mod tests;
