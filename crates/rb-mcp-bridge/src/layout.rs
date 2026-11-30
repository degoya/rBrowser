//! Where the bridge lives and what it knows of the app (RB-099-40).
//!
//! The package ships `rbrowser-mcp(.exe)` beside the program. On Windows, where a running
//! program's file cannot be replaced, the app copies it at every start to
//! `<local>/mcp-bridge/rbrowser-mcp.exe` (`<local>` is `rb_config::local_dir`, so the portable
//! mode keeps it in its `data\local\`, which an update never moves) with a [`Manifest`] beside it:
//! the program to start for `mcp.stdioAutoStart` and the user settings file. That one stable
//! path is what the MCP setup registers, so an entry survives every update; a copy that still
//! runs when the app brings a new one is renamed into `retired/` (Windows renames a running
//! program, it only refuses to delete it) and removed at a later start, once it ended.
//!
//! Elsewhere no file is locked: the bridge runs beside the program and finds everything there.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The bridge's folder inside the local folder.
pub const BRIDGE_DIR: &str = "mcp-bridge";
/// Inside [`BRIDGE_DIR`]: the copies replaced while they still ran.
pub const RETIRED_DIR: &str = "retired";
/// Inside [`BRIDGE_DIR`]: the [`Manifest`].
pub const MANIFEST_FILE: &str = "bridge.json";
/// The version of the [`Manifest`].
pub const MANIFEST_VERSION: u32 = 1;
/// The most bytes read of a manifest; anything larger is not ours.
const MAX_MANIFEST: u64 = 4 * 1024;

/// The bridge's file name: `rbrowser-mcp.exe` on Windows (`windows`), else `rbrowser-mcp`.
#[must_use]
pub const fn bridge_file_name(windows: bool) -> &'static str {
    if windows {
        "rbrowser-mcp.exe"
    } else {
        "rbrowser-mcp"
    }
}

/// The program's file name beside the bridge: `rbrowser.exe` on Windows, else `rbrowser`.
#[must_use]
pub const fn program_file_name(windows: bool) -> &'static str {
    if windows { "rbrowser.exe" } else { "rbrowser" }
}

/// Whether `name` is the file name of rBrowser's program on Windows (`windows`) or elsewhere:
/// [`program_file_name`], or the development build's `rbrowser-nosandbox(.exe)`.
#[must_use]
pub fn is_program_name(name: &str, windows: bool) -> bool {
    let stem = if windows {
        match name.strip_suffix(".exe") {
            Some(stem) => stem,
            None => return false,
        }
    } else {
        name
    };
    matches!(stem, "rbrowser" | "rbrowser-nosandbox")
}

/// `<local>/mcp-bridge`.
#[must_use]
pub fn bridge_dir(local: &Path) -> PathBuf {
    local.join(BRIDGE_DIR)
}

/// The copy the MCP setup registers: `<local>/mcp-bridge/rbrowser-mcp(.exe)`.
#[must_use]
pub fn copy_path(local: &Path, windows: bool) -> PathBuf {
    bridge_dir(local).join(bridge_file_name(windows))
}

/// `<local>/mcp-bridge/bridge.json`.
#[must_use]
pub fn manifest_path(local: &Path) -> PathBuf {
    bridge_dir(local).join(MANIFEST_FILE)
}

/// `<local>/mcp-bridge/retired`.
#[must_use]
pub fn retired_dir(local: &Path) -> PathBuf {
    bridge_dir(local).join(RETIRED_DIR)
}

/// The name a replaced copy `name` gets in [`retired_dir`]; `stamp` makes it unique.
#[must_use]
pub fn retired_name(stamp: &str, name: &str) -> String {
    format!("{stamp}-{name}")
}

/// The local folder of a bridge at `exe` when it is the copy: the folder above `mcp-bridge`.
#[must_use]
pub fn local_of_copy(exe: &Path) -> Option<PathBuf> {
    let folder = exe.parent()?;
    if folder.file_name()? != BRIDGE_DIR {
        return None;
    }
    folder
        .parent()
        .filter(|local| !local.as_os_str().is_empty())
        .map(Path::to_path_buf)
}

/// What the app tells its bridge's copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    /// [`MANIFEST_VERSION`].
    pub version: u32,
    /// The program `mcp.stdioAutoStart` starts: rBrowser's own, absolute.
    pub program: PathBuf,
    /// The user settings file; `None` when the platform names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<PathBuf>,
}

impl Manifest {
    /// The manifest for the program at `program` with the user settings at `settings`.
    #[must_use]
    pub fn new(program: &Path, settings: Option<&Path>) -> Self {
        Self {
            version: MANIFEST_VERSION,
            program: program.to_path_buf(),
            settings: settings.map(Path::to_path_buf),
        }
    }
}

/// The manifest at `path` when it is one: at most [`MAX_MANIFEST`] bytes, this version, and a
/// program that is rBrowser's by its absolute path and file name - the bridge starts it.
#[must_use]
pub fn read_manifest(path: &Path) -> Option<Manifest> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_MANIFEST + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_MANIFEST {
        return None;
    }
    let manifest: Manifest = serde_json::from_slice(&bytes).ok()?;
    let program_ok = manifest.program.is_absolute()
        && manifest
            .program
            .file_name()
            .is_some_and(|name| is_program_name(&name.to_string_lossy(), cfg!(windows)));
    (manifest.version == MANIFEST_VERSION && program_ok).then_some(manifest)
}

/// What the bridge found about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    /// The local folder with the instance files.
    pub local: PathBuf,
    /// The program `mcp.stdioAutoStart` starts; `None` when it is not known.
    pub program: Option<PathBuf>,
    /// The user settings file; `None` when it is not known.
    pub settings: Option<PathBuf>,
}

/// The copy at `own`: its local folder by its place, the program and the settings from the
/// manifest beside it (none without one: the bridge still forwards, it only starts nothing).
#[must_use]
pub fn locate_copy(own: &Path) -> Option<Located> {
    let local = local_of_copy(own)?;
    let manifest = read_manifest(&manifest_path(&local));
    Some(Located {
        program: manifest.as_ref().map(|manifest| manifest.program.clone()),
        settings: manifest.and_then(|manifest| manifest.settings),
        local,
    })
}

/// The bridge at `own` beside the program: `local` and `settings` as the program finds them
/// (`rb_config::local_dir`, `rb_config::user_settings_path` - the portable marker beside it
/// included), the program its sibling. `None` without a local folder.
#[must_use]
pub fn locate_beside(
    own: &Path,
    windows: bool,
    local: Option<PathBuf>,
    settings: Option<PathBuf>,
) -> Option<Located> {
    Some(Located {
        local: local?,
        program: own
            .parent()
            .map(|folder| folder.join(program_file_name(windows))),
        settings,
    })
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
