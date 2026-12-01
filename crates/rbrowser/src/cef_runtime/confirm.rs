//! The person's confirmation of an own CEF runtime (RB-100-11): the folder and the SHA-256 of its
//! CEF library as the settings window showed them, and the digest of the runtime's manifest -
//! every file the copy takes, by path and SHA-256 - taken when the person confirmed, kept in
//! `<local>/cef-runtime/confirmed.json`, the person's data on this machine, never the config. Any
//! changed file of the runtime (another manifest) or another folder is no longer confirmed, and
//! the bundled runtime starts until the person confirms again.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// The file of the confirmation, in the runtime folder of the local folder.
pub const FILE: &str = "confirmed.json";
/// The bytes hashed at a time.
const CHUNK: usize = 1 << 20;

/// What the person confirmed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Confirmation {
    /// The distribution folder, as the setting names it.
    pub path: String,
    /// The SHA-256 of its CEF library as the window showed it, lower-case hex.
    pub sha256: String,
    /// The digest of the runtime's manifest - every file the copy takes, by path and SHA-256
    /// (`super::sync::digest`) - when the person confirmed; the copy is made only of these.
    #[serde(default)]
    pub manifest: String,
}

impl Confirmation {
    /// The confirmation of `path` with a library of `sha256` and a runtime of `manifest`.
    #[must_use]
    pub fn new(path: &str, sha256: &str, manifest: &str) -> Self {
        Self {
            path: path.trim().to_owned(),
            sha256: sha256.trim().to_ascii_lowercase(),
            manifest: manifest.trim().to_ascii_lowercase(),
        }
    }

    /// Whether this confirms the folder `path` (any runtime yet: the start reads the manifest
    /// only when there is a confirmation for the folder).
    #[must_use]
    pub fn names(&self, path: &str) -> bool {
        !self.manifest.is_empty() && same_folder(&self.path, path)
    }

    /// Whether this confirms the folder `path` with a runtime whose manifest has `manifest`.
    #[must_use]
    pub fn covers(&self, path: &str, manifest: &str) -> bool {
        self.names(path) && self.manifest.eq_ignore_ascii_case(manifest.trim())
    }

    /// Whether the window may show `path` with a library of `sha256` as confirmed.
    #[must_use]
    pub fn shows(&self, path: &str, sha256: &str) -> bool {
        self.names(path) && self.sha256.eq_ignore_ascii_case(sha256.trim())
    }
}

/// Whether `a` and `b` name the same folder on this platform.
#[must_use]
pub fn same_folder(a: &str, b: &str) -> bool {
    same_folder_on(cfg!(windows), a, b)
}

/// [`same_folder`] on Windows (`windows`: separators either way, no case) or elsewhere.
#[must_use]
pub fn same_folder_on(windows: bool, a: &str, b: &str) -> bool {
    let normal = |path: &str| {
        let path = path.trim();
        let path = if windows {
            path.replace('\\', "/").to_lowercase()
        } else {
            path.to_owned()
        };
        path.trim_end_matches('/').to_owned()
    };
    let (a, b) = (normal(a), normal(b));
    !a.is_empty() && a == b
}

/// The confirmation kept in the runtime folder `dir`; `None` without one or for one that does
/// not read.
#[must_use]
pub fn load(dir: &Path) -> Option<Confirmation> {
    let text = std::fs::read_to_string(dir.join(FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Keeps `confirmation` in the runtime folder `dir`, replacing the one before.
///
/// # Errors
///
/// The folder or the file cannot be written.
pub fn save(dir: &Path, confirmation: &Confirmation) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_vec_pretty(confirmation).map_err(io::Error::other)?;
    rb_util::fs::write_atomic(&dir.join(FILE), &text)
}

/// The SHA-256 of the file at `path`, lower-case hex, read in chunks.
///
/// # Errors
///
/// The file cannot be read.
pub fn sha256_of(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; CHUNK];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(buffer.get(..read).unwrap_or_default());
    }
    Ok(rb_util::hex(hasher.finalize().as_slice()))
}

/// A file's length and time, and its hash.
type Hashed = (u64, Option<SystemTime>, String);

/// The hashes the settings window asked for, by file.
static KNOWN: Mutex<Option<HashMap<PathBuf, Hashed>>> = Mutex::new(None);
/// The most files [`KNOWN`] keeps; it starts empty again beyond.
const KNOWN_MAX: usize = 1024;

/// [`sha256_of`], read again only when the file's length or time changed: the settings window
/// asks at every look, and a CEF library has hundreds of megabytes. The start never uses it: it
/// reads the files and verifies its copy ([`super::sync`]).
///
/// # Errors
///
/// The file cannot be read.
pub fn sha256_cached(path: &Path) -> io::Result<String> {
    let meta = std::fs::metadata(path)?;
    let (len, modified) = (meta.len(), meta.modified().ok());
    if modified.is_some()
        && let Some((known_len, known_time, hash)) = rb_util::lock(&KNOWN)
            .as_ref()
            .and_then(|known| known.get(path))
        && *known_len == len
        && *known_time == modified
    {
        return Ok(hash.clone());
    }
    let hash = sha256_of(path)?;
    let mut known = rb_util::lock(&KNOWN);
    let map = known.get_or_insert_with(HashMap::new);
    if map.len() >= KNOWN_MAX {
        map.clear();
    }
    map.insert(path.to_path_buf(), (len, modified, hash.clone()));
    Ok(hash)
}

#[cfg(test)]
#[path = "confirm_tests.rs"]
mod tests;
