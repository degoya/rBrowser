//! The macOS part of an own CEF runtime (RB-100-11), behind the seam every platform's part gives
//! (`platform`, `sync`, `relaunch`, `hold`): a copy of the whole bundle with the person's
//! framework ([`super::copy_bundle`]), made in a staging folder, its quarantine attribute removed
//! and signed ad hoc with the system's `codesign` before it takes its place (`super::sync`), then
//! run in place of this process (`exec`), before the bundled framework loads.

use std::io;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Command;

use super::check::Distribution;
use super::copy::{self, Synced};
use super::copy_bundle;
use super::layout::Platform;
use super::macho::Arch;
use super::sync::{self, Request, SyncError};

/// `exec` replaces this process: the start flushes its log first.
pub const REPLACES_PROCESS: bool = true;

/// The platform this build starts an own runtime on: macOS on this Mac's architecture.
pub fn platform() -> Option<Platform> {
    Arch::running().map(Platform::MacOs)
}

/// Brings the copy of the installed bundle with `distribution`'s framework (its runtime
/// confirmed with `manifest`) up to date under `base`, unquarantined and signed before it takes
/// its place.
///
/// # Errors
///
/// [`SyncError`]; `codesign` failing is [`SyncError::Io`].
pub fn sync(
    distribution: &Distribution,
    manifest: &str,
    program: &Path,
    base: &Path,
) -> Result<Synced, SyncError> {
    let plan = copy_bundle::plan(distribution, program)?;
    let app = copy_bundle::bundle_of(program)
        .ok_or_else(|| io::Error::other("the program lies in no .app bundle"))?;
    let target = copy::target_dir(base, distribution, manifest, &app);
    let source = distribution.root.to_string_lossy();
    let bundle = plan
        .exe
        .components()
        .next()
        .map(|part| part.as_os_str().to_owned())
        .unwrap_or_default();
    let request = Request {
        plan: &plan,
        target: &target,
        confirmed: manifest,
        program,
        source: &source,
        hash: &super::confirm::sha256_of,
    };
    sync::sync(&request, &|staged| finish(&staged.join(&bundle)))
}

/// Readies the staged bundle: the quarantine attribute off (a missing one is no failure), then
/// the ad hoc signature.
fn finish(bundle: &Path) -> io::Result<()> {
    if let Err(error) = copy_bundle::unquarantine_command(bundle).output() {
        tracing::warn!(%error, "xattr did not run on the copy");
    }
    let output = copy_bundle::codesign_command(bundle).output()?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(io::Error::other(format!(
        "codesign failed ({}): {}",
        output.status,
        said.trim()
    )))
}

/// Runs `command` (the copy's executable with this start's arguments) in place of this process;
/// returns only when that failed.
///
/// # Errors
///
/// The copy could not be run.
pub fn relaunch(command: &mut Command) -> io::Result<()> {
    Err(command.exec())
}

/// Nothing to hold on macOS: an update replaces the bundle by renaming.
pub fn hold(_program: &Path) {}
