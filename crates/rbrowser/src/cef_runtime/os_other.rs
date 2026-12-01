//! An own CEF runtime on a platform without CEF (RB-100-11): the seam every platform's part
//! gives (`platform`, `sync`, `relaunch`, `hold`), never available.

use std::io;
use std::path::Path;
use std::process::Command;

use super::check::Distribution;
use super::copy::Synced;
use super::layout::Platform;
use super::sync::SyncError;

/// Nothing is ever relaunched here.
pub const REPLACES_PROCESS: bool = false;

/// None: no CEF here.
pub fn platform() -> Option<Platform> {
    None
}

/// Never available.
///
/// # Errors
///
/// Always [`io::ErrorKind::Unsupported`].
pub fn sync(
    _distribution: &Distribution,
    _manifest: &str,
    _program: &Path,
    _base: &Path,
) -> Result<Synced, SyncError> {
    Err(io::Error::from(io::ErrorKind::Unsupported).into())
}

/// Never available.
///
/// # Errors
///
/// Always [`io::ErrorKind::Unsupported`].
pub fn relaunch(_command: &mut Command) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

/// Nothing to hold.
pub fn hold(_program: &Path) {}
