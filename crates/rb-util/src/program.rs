//! The installed program (RB-100-11): the executable whose folder holds the app's files - the
//! shell's `ui/`, `plugins/`, `node/`, `sidecar/`, the MCP bridge, the `portable` marker. Normally
//! that is the running executable. When rBrowser runs from the copy of a person's own CEF runtime
//! (`<local>/cef-runtime/<version>-<sha8>-<install8>/`, `rbrowser::cef_runtime`), the copy names
//! the installation once at its start ([`set_installed`], from the marker file the copy step wrote
//! beside it), and every lookup of the program folder follows it. Nothing a page, a project or an
//! MCP client sends reaches it.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The environment mark of a relaunch into or out of the copy of an own CEF runtime
/// (`rbrowser::cef_runtime::start`); every start of rBrowser by rBrowser itself (a restart, a
/// recent project, the updater) removes it, so the new start decides afresh.
pub const RELAUNCH_MARK_ENV: &str = "RB_CEF_RUNTIME";

/// The installation's executable, when this process runs from a copy.
static INSTALLED: OnceLock<PathBuf> = OnceLock::new();

/// Names the installation's executable for this process; only the first call counts. Whether
/// this call set it.
pub fn set_installed(exe: PathBuf) -> bool {
    INSTALLED.set(exe).is_ok()
}

/// Whether this process runs from a copy that named its installation.
#[must_use]
pub fn runs_from_copy() -> bool {
    INSTALLED.get().is_some()
}

/// The installation's executable: the one [`set_installed`] named, else the running one.
#[must_use]
pub fn exe() -> Option<PathBuf> {
    resolve(INSTALLED.get().map(PathBuf::as_path), || {
        std::env::current_exe().ok()
    })
}

/// [`exe`] as `std::env::current_exe` answers: the error when the running executable is
/// unknown and no installation was named.
///
/// # Errors
///
/// `std::env::current_exe`'s.
pub fn executable() -> std::io::Result<PathBuf> {
    INSTALLED
        .get()
        .cloned()
        .map_or_else(std::env::current_exe, Ok)
}

/// [`exe`] with the installation named (`installed`) and the running executable (`running`).
pub fn resolve(
    installed: Option<&Path>,
    running: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    installed.map(Path::to_path_buf).or_else(running)
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod tests;
