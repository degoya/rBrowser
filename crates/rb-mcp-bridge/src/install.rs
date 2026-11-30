//! The app's half (RB-099-40): at every start on Windows it copies the bridge the package ships
//! beside the program to `<local>/mcp-bridge/` ([`install`]), writes the [`Manifest`] beside it
//! ([`write_manifest`]) and removes the copies replaced while they ran ([`sweep`]). The folder is
//! the user's alone (`rb_process::create_private_dir`): the copy is a program an MCP client
//! starts, and the manifest names the program it starts in turn.

use std::io;
use std::path::{Path, PathBuf};

use crate::layout::{
    Manifest, bridge_dir, manifest_path, read_manifest, retired_dir, retired_name,
};

/// What [`install`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copied {
    /// The package ships no bridge beside the program (a build of the app alone).
    NotShipped,
    /// The copy holds the shipped bytes already.
    Unchanged,
    /// There was no copy; there is one now.
    New,
    /// The old copy went to `retired/`, the new one took its place.
    Replaced,
}

/// Copies the bridge at `shipped` into `<local>/mcp-bridge/` under its own name, unless the copy
/// there holds the same bytes. The new copy is written beside as `.<name>.<stamp>.new` - `stamp`
/// unique per start (time and process id), so two windows starting at once never write one
/// file - and renamed into place, so a client never starts half a file. A copy that differs is
/// renamed into `retired/` as `<stamp>-<name>` first, so one that still runs (Windows renames a
/// running program but never overwrites it) is no obstacle. A lost race is harmless: when a
/// step fails but the copy in place holds the shipped bytes (another start put it there), the
/// copy counts as [`Copied::Unchanged`].
///
/// # Errors
///
/// The folder cannot be made, or the new copy cannot be written or put in place and the copy
/// there is not the shipped one.
pub fn install(shipped: &Path, local: &Path, stamp: &str) -> io::Result<Copied> {
    let Some(name) = shipped.file_name().filter(|_| shipped.is_file()) else {
        return Ok(Copied::NotShipped);
    };
    let dir = bridge_dir(local);
    rb_process::create_private_dir(&dir)?;
    let copy = dir.join(name);
    let existed = copy.exists();
    if existed && same_bytes(shipped, &copy)? {
        return Ok(Copied::Unchanged);
    }
    let fresh = stage(shipped, local, stamp)?;
    place(shipped, &fresh, local, stamp, existed)
}

/// Writes the shipped bridge to its own temporary file beside the copy; its path.
pub(crate) fn stage(shipped: &Path, local: &Path, stamp: &str) -> io::Result<PathBuf> {
    let name = shipped.file_name().unwrap_or_default().to_string_lossy();
    let fresh = bridge_dir(local).join(format!(".{name}.{stamp}.new"));
    if let Err(error) = std::fs::copy(shipped, &fresh) {
        let _ = std::fs::remove_file(&fresh);
        return Err(error);
    }
    Ok(fresh)
}

/// Puts the staged `fresh` in the place of the copy, the copy there (`existed`) moved aside
/// first; the temporary file never stays.
pub(crate) fn place(
    shipped: &Path,
    fresh: &Path,
    local: &Path,
    stamp: &str,
    existed: bool,
) -> io::Result<Copied> {
    let name = shipped.file_name().unwrap_or_default().to_string_lossy();
    let copy = bridge_dir(local).join(&*name);
    let aside = existed.then(|| retired_dir(local).join(retired_name(stamp, &name)));
    let placed = swap(fresh, &copy, aside.as_deref());
    match placed {
        Ok(()) if existed => Ok(Copied::Replaced),
        Ok(()) => Ok(Copied::New),
        Err(error) => {
            let _ = std::fs::remove_file(fresh);
            if copy.exists() && same_bytes(shipped, &copy).unwrap_or(false) {
                Ok(Copied::Unchanged)
            } else {
                Err(error)
            }
        }
    }
}

/// Moves `copy` to `aside` (when given; one already gone is fine: another start moved it) and
/// `fresh` into its place.
fn swap(fresh: &Path, copy: &Path, aside: Option<&Path>) -> io::Result<()> {
    if let Some(aside) = aside {
        if let Some(retired) = aside.parent() {
            std::fs::create_dir_all(retired)?;
        }
        if let Err(error) = std::fs::rename(copy, aside)
            && error.kind() != io::ErrorKind::NotFound
        {
            return Err(error);
        }
    }
    std::fs::rename(fresh, copy)
}

/// Whether the files at `a` and `b` hold the same bytes.
fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    if std::fs::metadata(a)?.len() != std::fs::metadata(b)?.len() {
        return Ok(false);
    }
    Ok(std::fs::read(a)? == std::fs::read(b)?)
}

/// Writes `manifest` to `<local>/mcp-bridge/bridge.json` unless it is there already; whether it
/// was written.
///
/// # Errors
///
/// The folder or the file cannot be written.
pub fn write_manifest(local: &Path, manifest: &Manifest) -> io::Result<bool> {
    let path = manifest_path(local);
    if read_manifest(&path).as_ref() == Some(manifest) {
        return Ok(false);
    }
    rb_process::create_private_dir(&bridge_dir(local))?;
    let mut bytes = serde_json::to_vec_pretty(manifest).map_err(io::Error::other)?;
    bytes.push(b'\n');
    rb_util::fs::write_atomic(&path, &bytes)?;
    Ok(true)
}

/// What [`sweep`] did with the retired copies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Swept {
    /// Removed.
    pub removed: usize,
    /// Still there: one that runs cannot be removed on Windows; a later start tries again.
    pub kept: usize,
}

/// Removes every retired copy under `<local>/mcp-bridge/retired/` that can be removed.
#[must_use]
pub fn sweep(local: &Path) -> Swept {
    let mut swept = Swept::default();
    let Ok(entries) = std::fs::read_dir(retired_dir(local)) else {
        return swept;
    };
    for entry in entries.filter_map(Result::ok) {
        if std::fs::remove_file(entry.path()).is_ok() {
            swept.removed += 1;
        } else {
            swept.kept += 1;
        }
    }
    swept
}

#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
