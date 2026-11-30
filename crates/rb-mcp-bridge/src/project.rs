//! The project the bridge forwards for, found as `rbrowser mcp` finds it: `--project DIR` -
//! translated when it is a Linux path from WSL, made absolute, an existing folder - else the
//! first folder from the working folder upwards that holds `.rbrowser/config.json`. Never the
//! last project: without one the bridge takes the one running instance.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::paths;
use crate::run::exit;

/// What the bridge knows about where it was started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surroundings {
    /// The working folder (from WSL: the share path interop hands over).
    pub cwd: PathBuf,
    /// Whether paths are read the Windows way (Linux paths from WSL are translated).
    pub windows: bool,
    /// The WSL distribution of the caller, when started from WSL.
    pub distro: Option<String>,
}

impl Surroundings {
    /// The working folder `cwd` on Windows (`windows`) or not, with the distribution from the
    /// working folder on the share, else `wsl_distro` (`WSL_DISTRO_NAME`) when it is a valid name.
    #[must_use]
    pub fn new(cwd: &Path, windows: bool, wsl_distro: Option<String>) -> Self {
        let distro = paths::distro_from_cwd(&cwd.to_string_lossy())
            .or_else(|| wsl_distro.filter(|name| paths::valid_distro(name)));
        Self {
            cwd: cwd.to_path_buf(),
            windows,
            distro,
        }
    }
}

/// The project root for `given` (`--project`) in `surroundings`; `None` when none is given or
/// found.
///
/// # Errors
///
/// The exit code and the message: a Linux path without its distribution ([`exit::USAGE`]), a
/// folder that does not exist ([`exit::NO_PROJECT`]).
pub fn root(
    given: Option<&OsStr>,
    surroundings: &Surroundings,
) -> Result<Option<PathBuf>, (i32, String)> {
    let Some(given) = given else {
        return Ok(rb_config::discover(&surroundings.cwd)
            .map(|root| paths::absolute(&root, &surroundings.cwd)));
    };
    let written = given.to_string_lossy();
    let text = paths::translate(
        &written,
        surroundings.windows,
        surroundings.distro.as_deref(),
    )
    .map_err(|error| (exit::USAGE, format!("{written}: {error}")))?;
    let root = paths::absolute(Path::new(&text), &surroundings.cwd);
    if root.is_dir() {
        Ok(Some(root))
    } else {
        Err((
            exit::NO_PROJECT,
            format!("{} is not a folder", root.display()),
        ))
    }
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
