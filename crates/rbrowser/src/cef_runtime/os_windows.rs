//! The Windows x64 part of an own CEF runtime (RB-100-11), behind the seam every platform's part
//! gives (`platform`, `sync`, `relaunch`, `hold`): a flat copy of the runtime beside the
//! installation's `rbrowser.exe` and `rbrowser.dll` ([`super::copy`], [`WINDOWS`]), started
//! beside this process, which then ends.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use super::check::Distribution;
use super::copy::{self, Synced};
use super::layout::{Platform, WINDOWS};
use super::sync::{self, Request, SyncError};

/// `FILE_SHARE_READ`: others may read the file, never write, rename or delete it.
const FILE_SHARE_READ: u32 = 0x0000_0001;

/// The installation's `rbrowser.dll`, held while a copy runs ([`hold`]).
static HELD: OnceLock<File> = OnceLock::new();

/// Spawning leaves this process to end by itself.
pub const REPLACES_PROCESS: bool = false;

/// The platform this build starts an own runtime on: Windows x64.
pub fn platform() -> Option<Platform> {
    cfg!(target_arch = "x86_64").then_some(Platform::Windows)
}

/// Brings the copy of `distribution` (its runtime confirmed with `manifest`) for the installation
/// of `program` up to date under `base`.
///
/// # Errors
///
/// [`SyncError`].
pub fn sync(
    distribution: &Distribution,
    manifest: &str,
    program: &Path,
    base: &Path,
) -> Result<Synced, SyncError> {
    let install_dir = program
        .parent()
        .ok_or_else(|| io::Error::other("the program has no folder"))?;
    let plan = copy::plan_flat(distribution, install_dir, &WINDOWS)?;
    let target = copy::target_dir(base, distribution, manifest, install_dir);
    let source = distribution.root.to_string_lossy();
    let request = Request {
        plan: &plan,
        target: &target,
        confirmed: manifest,
        program,
        source: &source,
        hash: &super::confirm::sha256_of,
    };
    sync::sync(&request, &|_| Ok(()))
}

/// Starts `command` (the copy's `rbrowser.exe` with this start's arguments, the standard handles
/// passed on, so `rbrowser.com` relays the copy's output); this process ends after it. The
/// copy's exit code does not reach `rbrowser.com`: this process ends with 0 at once, so the
/// installation's files are free for an update.
///
/// # Errors
///
/// The copy did not start.
pub fn relaunch(command: &mut Command) -> io::Result<()> {
    command.spawn().map(drop)
}

/// While a copy runs, it holds the installation's `rbrowser.dll` open for reading only, so an
/// installer (MSI's Restart Manager, Scoop, winget) sees a running rBrowser and waits, as it does
/// for the installation's own window.
pub fn hold(program: &Path) {
    let Some(dll) = program.parent().map(|dir| dir.join("rbrowser.dll")) else {
        return;
    };
    match OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&dll)
    {
        Ok(file) => {
            let _ = HELD.set(file);
        }
        Err(error) => {
            tracing::warn!(%error, dll = %dll.display(), "the installation's library cannot be held");
        }
    }
}
