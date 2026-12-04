//! What the person confirmed of an unpacked extension folder (RB-100-14): when they add one -
//! by their command, a trusted project's recommendation or a new row in the settings window -
//! the folder's digest is kept beside rBrowser's local data (`extension-pins.json`), and a start
//! loads the folder only while its files still give that digest. A `git pull` that changes the
//! extension's code or manifest therefore stops it loading until the person adds it again.
//!
//! The digest is the manifest pattern of the own CEF runtime (RB-100-11,
//! [`crate::cef_runtime::sync::digest`]): each file's relative path and SHA-256, sorted. A link
//! or junction anywhere in the folder is refused (Chromium would follow it out of the folder),
//! and so is a folder of more than [`Limits::DEFAULT`] - the start hashes every folder before
//! CEF starts, so its cost stays bounded. What is pinned is the folder's path: a pin is never
//! carried to another folder.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rb_config::UnpackedExtension;
use serde::{Deserialize, Serialize};

use super::folder::{FolderError, check};
use super::manifest::MANIFEST_FILE;
use crate::cef_runtime::confirm::sha256_of;
use crate::cef_runtime::sync::{Entry, digest as manifest_digest};

/// The file of the pins in rBrowser's local folder.
pub const FILE_NAME: &str = "extension-pins.json";

/// The most a folder may hold to be confirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Files and folders, counted together.
    pub entries: usize,
    /// The files' bytes together.
    pub bytes: u64,
}

impl Limits {
    /// 5000 entries, 64 MiB: an extension's build is far smaller; a source tree with its
    /// `node_modules` is refused with the advice to name the build folder.
    pub const DEFAULT: Self = Self {
        entries: 5000,
        bytes: 64 * 1024 * 1024,
    };
}

/// The confirmed folders: each folder's digest, by its path in lower case (Windows paths).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pins {
    #[serde(default)]
    folders: BTreeMap<String, String>,
}

impl Pins {
    /// The key of `folder`: its path in lower case, without a trailing separator.
    pub fn key(folder: &Path) -> String {
        let text = folder.to_string_lossy();
        let trimmed = text.trim();
        let bare = trimmed.trim_end_matches(['/', '\\']);
        // A root (`/`, `C:\`) keeps its separator.
        if bare.is_empty() || bare.ends_with(':') {
            trimmed.to_lowercase()
        } else {
            bare.to_lowercase()
        }
    }

    /// The digest the person confirmed for `folder`.
    pub fn get(&self, folder: &Path) -> Option<&str> {
        self.folders.get(&Self::key(folder)).map(String::as_str)
    }

    /// Confirms `folder` with `digest`.
    pub fn set(&mut self, folder: &Path, digest: String) {
        self.folders.insert(Self::key(folder), digest);
    }

    /// Forgets `folder`; whether it was confirmed.
    pub fn remove(&mut self, folder: &Path) -> bool {
        self.folders.remove(&Self::key(folder)).is_some()
    }

    /// The pins in `file`; none when it is missing or broken - nothing loads unconfirmed.
    pub fn read(file: &Path) -> Self {
        let Ok(text) = fs::read(file) else {
            return Self::default();
        };
        serde_json::from_slice(&text).unwrap_or_else(|error| {
            tracing::warn!(%error, file = %file.display(), "the extension pins cannot be read");
            Self::default()
        })
    }

    /// Writes the pins to `file` whole, its folder made when missing.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    pub fn write(&self, file: &Path) -> io::Result<()> {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        rb_util::fs::write_atomic(file, &text)
    }
}

/// One read-modify-write of the pins file at a time.
static WRITE: Mutex<()> = Mutex::new(());
/// The folders confirmed since this instance started, by [`Pins::key`].
static CONFIRMED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// The digest of `folder` within [`Limits::DEFAULT`].
///
/// # Errors
///
/// A link in it, more than the limits, or a file that cannot be read.
pub fn digest(folder: &Path) -> Result<String, FolderError> {
    digest_within(folder, Limits::DEFAULT)
}

/// One file of a folder: its path relative to the folder (`/` between the parts), where it is,
/// its length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderFile {
    pub relative: String,
    pub path: PathBuf,
    pub len: u64,
}

/// The digest of `folder`: every file below it by its relative path and SHA-256
/// ([`files_within`]).
///
/// # Errors
///
/// [`FolderError::Link`], [`FolderError::FolderTooLarge`], [`FolderError::FolderUnreadable`].
pub fn digest_within(folder: &Path, limits: Limits) -> Result<String, FolderError> {
    let entries = files_within(folder, limits)?
        .into_iter()
        .map(|file| {
            Ok(Entry {
                sha256: sha256_of(&file.path).map_err(unreadable)?,
                path: file.relative,
                len: file.len,
                mtime: None,
            })
        })
        .collect::<Result<Vec<_>, FolderError>>()?;
    Ok(manifest_digest(&entries))
}

fn unreadable(error: io::Error) -> FolderError {
    FolderError::FolderUnreadable(error.to_string())
}

/// Every file below `folder`; a link refused, more than `limits` refused before a byte too many
/// is read.
///
/// # Errors
///
/// [`FolderError::Link`], [`FolderError::FolderTooLarge`], [`FolderError::FolderUnreadable`].
pub fn files_within(folder: &Path, limits: Limits) -> Result<Vec<FolderFile>, FolderError> {
    let mut files = Vec::new();
    let mut entries = 0_usize;
    let mut bytes = 0_u64;
    let mut pending = vec![(folder.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = pending.pop() {
        for item in fs::read_dir(&dir).map_err(unreadable)? {
            let item = item.map_err(unreadable)?;
            let name = item.file_name().into_string().map_err(|_| {
                FolderError::FolderUnreadable(format!("a name in {prefix:?} is not Unicode"))
            })?;
            let relative = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            entries += 1;
            if entries > limits.entries {
                return Err(FolderError::FolderTooLarge);
            }
            let path = item.path();
            let meta = fs::symlink_metadata(&path).map_err(unreadable)?;
            let kind = meta.file_type();
            // `is_symlink` is also true for a Windows junction (a name-surrogate reparse point).
            if kind.is_symlink() {
                return Err(FolderError::Link(relative));
            }
            if kind.is_dir() {
                pending.push((path, relative));
                continue;
            }
            if !kind.is_file() {
                return Err(FolderError::FolderUnreadable(format!(
                    "{relative} is not a regular file"
                )));
            }
            bytes = bytes.saturating_add(meta.len());
            if bytes > limits.bytes {
                return Err(FolderError::FolderTooLarge);
            }
            files.push(FolderFile {
                relative,
                path,
                len: meta.len(),
            });
        }
    }
    Ok(files)
}

/// Whether `folder` is what the person confirmed in `pins`; a folder without a pin is not
/// hashed at all.
///
/// # Errors
///
/// [`FolderError::Unconfirmed`], [`FolderError::Changed`] or why it cannot be hashed.
pub fn verify(folder: &Path, pins: &Pins) -> Result<(), FolderError> {
    let pinned = pins.get(folder).ok_or(FolderError::Unconfirmed)?;
    if digest(folder)?.eq_ignore_ascii_case(pinned) {
        Ok(())
    } else {
        Err(FolderError::Changed)
    }
}

/// Confirms `folder` as it is now in the pins `file`, and for the rest of this run.
///
/// # Errors
///
/// The folder cannot be hashed, or the file not written.
pub fn pin_in(file: &Path, folder: &Path) -> Result<(), FolderError> {
    let digest = digest(folder)?;
    let _one = rb_util::lock(&WRITE);
    let mut pins = Pins::read(file);
    pins.set(folder, digest);
    pins.write(file)
        .map_err(|error| FolderError::PinNotSaved(error.to_string()))?;
    rb_util::lock(&CONFIRMED).insert(Pins::key(folder));
    Ok(())
}

/// Whether the person confirmed `folder` since this instance started.
pub fn confirmed_since_start(folder: &Path) -> bool {
    rb_util::lock(&CONFIRMED).contains(&Pins::key(folder))
}

/// The folder an entry of the list names: its path, or the folder of the `manifest.json` it
/// names.
fn folder_of(path: &str) -> PathBuf {
    let mut folder = PathBuf::from(path.trim());
    if folder
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(MANIFEST_FILE))
    {
        folder.pop();
    }
    folder
}

/// The person wrote their list from `before` to `now`: each folder new in it is pinned as it
/// is now, unless it is pinned already (their command pinned it just before), each folder taken
/// out is forgotten. A folder that stayed keeps its pin: switching a changed one back on
/// confirms nothing. Answers the new entries that could not be pinned, with the reason.
pub fn list_changed_in(
    file: &Path,
    before: &[UnpackedExtension],
    now: &[UnpackedExtension],
) -> Vec<(String, FolderError)> {
    let keys = |list: &[UnpackedExtension]| -> BTreeSet<String> {
        list.iter()
            .map(|entry| Pins::key(&folder_of(&entry.path)))
            .collect()
    };
    let (old, new) = (keys(before), keys(now));
    let mut failed = Vec::new();
    let _one = rb_util::lock(&WRITE);
    let mut pins = Pins::read(file);
    let mut changed = false;
    for key in old.difference(&new) {
        changed |= pins.folders.remove(key).is_some();
    }
    for entry in now {
        let key = Pins::key(&folder_of(&entry.path));
        // A row the settings window added before its folder was picked names nothing yet.
        if entry.path.trim().is_empty() || old.contains(&key) || pins.folders.contains_key(&key) {
            continue;
        }
        match check(&entry.path).and_then(|found| digest(&found.folder).map(|d| (found, d))) {
            Ok((found, digest)) => {
                pins.set(&found.folder, digest);
                rb_util::lock(&CONFIRMED).insert(Pins::key(&found.folder));
                changed = true;
            }
            Err(error) => failed.push((entry.path.clone(), error)),
        }
    }
    if changed && let Err(error) = pins.write(file) {
        let error = FolderError::PinNotSaved(error.to_string());
        failed.extend(
            now.iter()
                .filter(|entry| !old.contains(&Pins::key(&folder_of(&entry.path))))
                .map(|entry| (entry.path.clone(), error.clone())),
        );
    }
    failed
}

/// The pins file in rBrowser's local folder (`None` without one).
pub fn default_file() -> Option<PathBuf> {
    rb_config::local_dir().map(|dir| dir.join(FILE_NAME))
}

/// The pins of [`default_file`]; none without it.
pub fn read_default() -> Pins {
    default_file()
        .map(|file| Pins::read(&file))
        .unwrap_or_default()
}

/// [`pin_in`] the default file.
///
/// # Errors
///
/// As [`pin_in`]; [`FolderError::PinNotSaved`] without a local folder.
pub fn pin(folder: &Path) -> Result<(), FolderError> {
    let file = default_file()
        .ok_or_else(|| FolderError::PinNotSaved("rBrowser has no local folder".to_owned()))?;
    pin_in(&file, folder)
}

/// [`list_changed_in`] the default file.
pub fn list_changed(
    before: &[UnpackedExtension],
    now: &[UnpackedExtension],
) -> Vec<(String, FolderError)> {
    match default_file() {
        Some(file) => list_changed_in(&file, before, now),
        None => Vec::new(),
    }
}

#[cfg(test)]
#[path = "pin_tests.rs"]
mod tests;
