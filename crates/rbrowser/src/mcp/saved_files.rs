//! The files of MCP code mode's saved scripts (RB-110-21): `<root>/<mcp.scripts.dir>/<name>.js`,
//! `.rbrowser/scripts` by default. The folder must stay inside `.rbrowser/scripts` - workspace
//! trust hashes that folder, so a script anywhere else would run without anyone having trusted
//! it - and is reached without a link on the way; a file is read only where it lies (no link),
//! at most `MAX_CODE_BYTES`. [`scan`] lists the folder for the catalogue, [`fingerprint`] tells a
//! change, [`read_trusted`] reads one script for a run: the trust checked from the files before
//! and once more after the read, as a flow's (`crate::flows::gate`).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use rb_mcp::ToolFailure;
use rb_mcp::scripts::MAX_CODE_BYTES;
use rb_mcp::scripts::saved::{
    self, BAD_DIR, DEFAULT_DIR, EXTENSION, INVALID, MAX_SCRIPTS, NOT_FOUND, SavedEntry,
    SavedScript, UNTRUSTED,
};
use rb_util::fs::{is_link, path_below, relative};

use crate::flows::gate;

/// The folder of the saved scripts of `root` for the setting `dir`.
///
/// # Errors
///
/// `scripts.bad_dir` when `dir` is absolute, climbs with `..`, leaves `.rbrowser/scripts` or
/// runs through a link.
pub fn scripts_dir(root: &Path, dir: &str) -> Result<PathBuf, ToolFailure> {
    let spelled = dir.replace('\\', "/");
    let relative = spelled.trim_start_matches("./").trim_end_matches('/');
    let normal = Path::new(relative)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    let inside = relative
        .strip_prefix(DEFAULT_DIR)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    let bad = || {
        ToolFailure::new(
            BAD_DIR,
            format!(
                "mcp.scripts.dir {dir:?} must be {DEFAULT_DIR} or a folder inside it, reached \
                 without a link (workspace trust covers only that folder)"
            ),
        )
        .with_setting(saved::DIR_KEY)
    };
    if !normal || !inside {
        return Err(bad());
    }
    path_below(root, relative).ok_or_else(bad)
}

/// Every `<name>.js` with a valid name in the folder `dir` of `root`, by name, at most
/// `MAX_SCRIPTS`: its entry - the head, or why it is no saved script - and its text when it
/// reads. A folder that is not there or not allowed has none.
#[must_use]
pub fn scan(root: &Path, dir: &str) -> Vec<(SavedEntry, Option<String>)> {
    let Ok(folder) = scripts_dir(root, dir) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return Vec::new();
    };
    let mut files: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            script_name(&path).map(|name| (name, path))
        })
        .collect();
    files.sort();
    files.truncate(MAX_SCRIPTS);
    files
        .into_iter()
        .map(|(name, path)| {
            let path_text = relative(root, &path);
            match read(&path) {
                Ok(code) => {
                    let head = saved::parse(&code);
                    let entry = SavedEntry {
                        name,
                        path: path_text,
                        head,
                    };
                    (entry, Some(code))
                }
                Err(reason) => {
                    let entry = SavedEntry {
                        name,
                        path: path_text,
                        head: Err(reason),
                    };
                    (entry, None)
                }
            }
        })
        .collect()
}

/// A value that changes when a file of `folder` is added, changed or removed: the names, sizes
/// and modification times of its entries. A folder that is not there has the value of an empty
/// one.
#[must_use]
pub fn fingerprint(folder: &Path) -> u64 {
    let mut entries: Vec<(String, u64, u128)> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| {
                    let meta = std::fs::symlink_metadata(entry.path()).ok();
                    let size = meta.as_ref().map_or(0, std::fs::Metadata::len);
                    let modified = meta
                        .and_then(|meta| meta.modified().ok())
                        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                        .map_or(0, |since| since.as_nanos());
                    (
                        entry.file_name().to_string_lossy().into_owned(),
                        size,
                        modified,
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    entries.sort();
    let mut hasher = DefaultHasher::new();
    entries.hash(&mut hasher);
    hasher.finish()
}

/// The saved script `name` of `root` to run now: its file read where it lies, its head parsed,
/// the workspace trusted by the store at `store` before and after the read.
///
/// # Errors
///
/// `scripts.not_found`, `scripts.bad_dir`, `scripts.untrusted` (no decision for this form of
/// the project, or it changed during the read) or `scripts.invalid` (too long, no valid head).
pub fn read_trusted(
    root: &Path,
    dir: &str,
    store: Option<&Path>,
    name: &str,
) -> Result<SavedScript, ToolFailure> {
    let not_found =
        || ToolFailure::new(NOT_FOUND, format!("the project has no saved script {name}"));
    if !saved::valid_name(name) {
        return Err(not_found());
    }
    let path = scripts_dir(root, dir)?.join(format!("{name}.{EXTENSION}"));
    if is_link(&path) || !path.is_file() {
        return Err(not_found());
    }
    let hash = gate::trusted_hash(root, store).map_err(|_| untrusted())?;
    let file = relative(root, &path);
    let invalid = |reason: String| ToolFailure::new(INVALID, format!("{file}: {reason}"));
    let code = read(&path).map_err(invalid)?;
    let head = saved::parse(&code).map_err(invalid)?;
    gate::still_trusted(root, store, &hash).map_err(|_| untrusted())?;
    Ok(SavedScript {
        name: name.to_owned(),
        head,
        code,
    })
}

/// The refusal of a script in a workspace nobody trusted in this form.
fn untrusted() -> ToolFailure {
    ToolFailure::new(
        UNTRUSTED,
        "the saved scripts of this project run only after a person trusted its workspace in \
         rBrowser, in its current form; no tool can trust it",
    )
}

/// The name of the saved script at `path`: a `.js` file (or a link, which [`read`] refuses)
/// whose stem is a valid name.
fn script_name(path: &Path) -> Option<String> {
    if path.extension()? != EXTENSION || !(path.is_file() || is_link(path)) {
        return None;
    }
    let name = path.file_stem()?.to_str()?;
    saved::valid_name(name).then(|| name.to_owned())
}

/// The text of the file at `path`: never through a link, at most `MAX_CODE_BYTES`.
fn read(path: &Path) -> Result<String, String> {
    if is_link(path) {
        return Err("the file is a link; a saved script is read only where it lies".to_owned());
    }
    let length = std::fs::metadata(path)
        .map_err(|error| error.to_string())?
        .len();
    if length > u64::try_from(MAX_CODE_BYTES).unwrap_or(u64::MAX) {
        return Err(format!("the file is longer than {MAX_CODE_BYTES} bytes"));
    }
    std::fs::read_to_string(path).map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "saved_files_tests.rs"]
mod tests;
