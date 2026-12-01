//! Making and replacing the copy of a person's own CEF runtime (RB-100-11), the same on every
//! platform. Under the copy's lock (`<copy>.lock`, so two starts never write one copy):
//!
//! 1. The runtime's manifest - each file's relative path and SHA-256 - is what the person
//!    confirmed ([`digest`]); a file whose length and time are those the copy recorded keeps its
//!    recorded hash, the others are read again.
//! 2. **Up to date** is decided by the *source*: the manifest of the runtime and the program's
//!    files as recorded when the copy was made ([`STATE`]). The copy itself is never compared
//!    with the source (signing changes it on macOS).
//! 3. Otherwise the whole copy is made new in `<copy>.staging`: each file copied and its copy
//!    hashed against the manifest - nothing that was not verified is ever loaded - then finished
//!    by the platform (modes, signature), then renamed into place; the old copy is renamed away
//!    first and removed. A copy that a running rBrowser holds (`<copy>.run`, shared by every
//!    process that runs from it) is never replaced: the start runs the bundled runtime and says
//!    so. A half-made copy never takes the place of a whole one.
//! 4. Older copies of the same installation that nothing runs from are removed ([`cleanup`]).

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use super::copy::{self, Item, Plan, Synced};

/// What the copy recorded of its source, in the copy's folder.
pub const STATE: &str = ".source.json";

/// One file of a manifest: its path in the copy, the source's length and time, its SHA-256.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// The path, `/` between its parts.
    pub path: String,
    /// The source's length.
    pub len: u64,
    /// The source's modification time, nanoseconds since the epoch.
    #[serde(default)]
    pub mtime: Option<u64>,
    /// The SHA-256, lower-case hex.
    pub sha256: String,
}

/// What a copy recorded of its source.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceState {
    /// The runtime's manifest.
    pub runtime: Vec<Entry>,
    /// The program's files.
    pub program: Vec<Entry>,
}

/// The SHA-256 of a file.
pub type Hash<'a> = &'a dyn Fn(&Path) -> io::Result<String>;

/// Why a sync did not give a copy.
#[derive(Debug)]
pub enum SyncError {
    /// The runtime is no longer the one the person confirmed (or changed while it was copied).
    Changed,
    /// A running rBrowser holds the copy that would have to be replaced.
    InUse,
    /// A file could not be read or written.
    Io(io::Error),
}

impl From<io::Error> for SyncError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// What a sync needs.
pub struct Request<'a> {
    /// The files.
    pub plan: &'a Plan,
    /// The copy's folder.
    pub target: &'a Path,
    /// The manifest digest the person confirmed.
    pub confirmed: &'a str,
    /// The installation's executable, for the marker.
    pub program: &'a Path,
    /// The distribution folder the setting names, for the marker.
    pub source: &'a str,
    /// Reads a file's SHA-256 (never a cache).
    pub hash: Hash<'a>,
}

/// The manifest's digest: the SHA-256 of `<sha256>  <path>` per line, sorted by path.
#[must_use]
pub fn digest(entries: &[Entry]) -> String {
    let mut lines: Vec<String> = entries
        .iter()
        .map(|entry| format!("{}  {}\n", entry.sha256, entry.path))
        .collect();
    lines.sort();
    rb_util::hex(Sha256::digest(lines.concat().as_bytes()).as_slice())
}

/// The manifest of `items`, a file whose length and time `known` recorded keeping its hash.
///
/// # Errors
///
/// A file cannot be read.
pub fn entries(items: &[Item], known: &[Entry], hash: Hash<'_>) -> io::Result<Vec<Entry>> {
    items
        .iter()
        .map(|item| {
            let (len, mtime) = stat(&item.from)?;
            let path = key(&item.to);
            let recorded = known.iter().find(|entry| {
                entry.path == path && entry.len == len && entry.mtime == mtime && mtime.is_some()
            });
            let sha256 = match recorded {
                Some(entry) => entry.sha256.clone(),
                None => hash(&item.from)?,
            };
            Ok(Entry {
                path,
                len,
                mtime,
                sha256,
            })
        })
        .collect()
}

/// Whether `a` and `b` list the same files with the same length, time and hash, in any order.
#[must_use]
pub fn same_files(a: &[Entry], b: &[Entry]) -> bool {
    a.len() == b.len() && a.iter().all(|entry| b.contains(entry))
}

/// Whether the program's files `now` have the length and time `recorded` noted, by path.
#[must_use]
pub fn same_stats(recorded: &[Entry], now: &[Entry]) -> bool {
    recorded.len() == now.len()
        && recorded.iter().all(|entry| {
            now.iter().any(|other| {
                other.path == entry.path && other.len == entry.len && other.mtime == entry.mtime
            })
        })
}

/// The length and time of the file at `path`.
///
/// # Errors
///
/// The file cannot be read.
pub fn stat(path: &Path) -> io::Result<(u64, Option<u64>)> {
    let meta = fs::metadata(path)?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|since| u64::try_from(since.as_nanos()).ok());
    Ok((meta.len(), mtime))
}

/// The state the copy in `dir` recorded; `None` without one.
#[must_use]
pub fn read_state(dir: &Path) -> Option<SourceState> {
    serde_json::from_str(&fs::read_to_string(dir.join(STATE)).ok()?).ok()
}

/// The file beside the copy's folder `target` with `suffix`: `<target>.lock`, `<target>.run`.
#[must_use]
pub fn sibling(target: &Path, suffix: &str) -> PathBuf {
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    target.with_file_name(format!("{name}.{suffix}"))
}

/// Opens (makes) the lock file at `path`.
///
/// # Errors
///
/// It cannot be opened.
pub fn lock_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

/// Brings the copy of `request` up to date (see the module); `finish` readies a staged copy.
///
/// # Errors
///
/// [`SyncError`].
pub fn sync(
    request: &Request<'_>,
    finish: &dyn Fn(&Path) -> io::Result<()>,
) -> Result<Synced, SyncError> {
    let target = request.target;
    let base = target
        .parent()
        .ok_or_else(|| io::Error::other("the copy has no folder"))?;
    fs::create_dir_all(base)?;
    let lock = lock_file(&sibling(target, "lock"))?;
    lock.lock()?;
    let stored = read_state(target).unwrap_or_default();
    let runtime = entries(&request.plan.runtime, &stored.runtime, request.hash)?;
    if digest(&runtime) != request.confirmed {
        return Err(SyncError::Changed);
    }
    let program = entries(&request.plan.program, &stored.program, request.hash)?;
    let exe = target.join(&request.plan.exe);
    let marker = copy::read_marker(target);
    let current = same_files(&stored.runtime, &runtime)
        && same_files(&stored.program, &program)
        && exe.is_file()
        && marker.is_some_and(|marker| {
            marker.program == request.program && marker.source == request.source
        });
    if current {
        cleanup(base, target);
        return Ok(Synced { exe, copied: 0 });
    }
    let run = lock_file(&sibling(target, "run"))?;
    if target.exists() {
        match run.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Err(SyncError::InUse),
            Err(fs::TryLockError::Error(error)) => return Err(error.into()),
        }
    }
    let staging = sibling(target, "staging");
    let copied = stage(request, &staging, &runtime, &program, finish);
    let copied = match copied {
        Ok(copied) => copied,
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    };
    swap(target, &staging)?;
    drop(run);
    cleanup(base, target);
    Ok(Synced { exe, copied })
}

/// Makes the whole copy in `staging`: every file copied and verified, finished, its state and
/// marker written; how many files.
fn stage(
    request: &Request<'_>,
    staging: &Path,
    runtime: &[Entry],
    program: &[Entry],
    finish: &dyn Fn(&Path) -> io::Result<()>,
) -> Result<usize, SyncError> {
    if staging.exists() {
        fs::remove_dir_all(staging)?;
    }
    let plan = request.plan;
    let into = staging.join(&plan.runtime_into);
    let pairs = plan
        .runtime
        .iter()
        .zip(runtime)
        .map(|(item, entry)| (item, into.join(&item.to), entry))
        .chain(
            plan.program
                .iter()
                .zip(program)
                .map(|(item, entry)| (item, staging.join(&item.to), entry)),
        );
    let mut copied = 0;
    for (item, to, entry) in pairs {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&item.from, &to)?;
        if (request.hash)(&to)? != entry.sha256 {
            return Err(SyncError::Changed);
        }
        copied += 1;
    }
    finish(staging)?;
    let state = SourceState {
        runtime: runtime.to_vec(),
        program: program.to_vec(),
    };
    let text = serde_json::to_vec_pretty(&state).map_err(io::Error::other)?;
    rb_util::fs::write_atomic(&staging.join(STATE), &text)?;
    copy::write_marker(staging, request.program, request.source)?;
    Ok(copied)
}

/// Puts `staging` in the place of `target`: the old copy renamed away first, then removed. A copy
/// that cannot be renamed (in use) stays and the staging goes.
fn swap(target: &Path, staging: &Path) -> Result<(), SyncError> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let old = sibling(target, &format!("old-{stamp}"));
    if target.exists()
        && let Err(error) = fs::rename(target, &old)
    {
        let _ = fs::remove_dir_all(staging);
        return Err(match error.kind() {
            io::ErrorKind::PermissionDenied | io::ErrorKind::ResourceBusy => SyncError::InUse,
            _ => SyncError::Io(error),
        });
    }
    if let Err(error) = fs::rename(staging, target) {
        if old.exists() {
            let _ = fs::rename(&old, target);
        }
        let _ = fs::remove_dir_all(staging);
        return Err(SyncError::Io(error));
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

/// The installation key of a copy's folder name, its last `-` part (`158.0.6-ab12cd34-0f1e2d3c`).
#[must_use]
pub fn install_of(name: &str) -> Option<&str> {
    copy_name(name)
        .rsplit('-')
        .next()
        .filter(|key| key.len() == 8 && key.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// The copy's own name of a folder in the runtime folder: `<copy>`, `<copy>.staging`,
/// `<copy>.old-<n>` all belong to `<copy>`.
#[must_use]
pub fn copy_name(name: &str) -> &str {
    name.split_once(".staging")
        .or_else(|| name.split_once(".old-"))
        .map_or(name, |(copy, _)| copy)
}

/// Removes the folders of `base` that belong to other copies of `target`'s installation - older
/// runtimes, left staging and old folders - when nothing runs from them and no sync holds them.
/// Best effort: what cannot be removed now goes at a later start.
pub fn cleanup(base: &Path, target: &Path) {
    let Some(name) = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
    else {
        return;
    };
    let Some(install) = install_of(&name).map(str::to_owned) else {
        return;
    };
    let Ok(listing) = fs::read_dir(base) else {
        return;
    };
    for entry in listing.flatten() {
        let found = entry.file_name().to_string_lossy().into_owned();
        let owner = copy_name(&found);
        if owner == name || install_of(owner) != Some(install.as_str()) || !entry.path().is_dir() {
            continue;
        }
        let owner_dir = base.join(owner);
        let (Ok(sync_lock), Ok(run_lock)) = (
            lock_file(&sibling(&owner_dir, "lock")),
            lock_file(&sibling(&owner_dir, "run")),
        ) else {
            continue;
        };
        if sync_lock.try_lock().is_ok() && run_lock.try_lock().is_ok() {
            let removed = fs::remove_dir_all(entry.path());
            tracing::info!(folder = %entry.path().display(), ok = removed.is_ok(), "an older copy of the own CEF runtime removed");
        }
    }
}

/// `path` as a manifest names it: `/` between its parts.
fn key(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
