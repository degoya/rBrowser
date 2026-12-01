//! The start's decision (RB-100-11), before any CEF initialisation: run on (the bundled runtime,
//! or this process is the copy already), start the copy of the person's own runtime and end, or
//! run the bundled runtime and say why the own one cannot start. Pure over its [`Effects`], so
//! every branch is tested on Linux; `super::start` gives the real ones.
//!
//! Two rules keep a start from ever starting itself again: a program that runs from below a
//! copy folder never makes or starts a copy ([`Start::below_base`]), and a program that a
//! relaunch started ([`Start::relaunched`], an environment mark) never relaunches.

use std::io;
use std::path::{Path, PathBuf};

use super::check::{Distribution, Problem};
use super::confirm::Confirmation;
use super::sync::SyncError;

/// What the start knows before it decides.
#[derive(Clone, Copy, Debug)]
pub struct Start<'a> {
    /// The setting's value.
    pub setting: &'a str,
    /// Whether this program can run a copy (the platform, Windows' sandboxed start).
    pub supported: bool,
    /// Whether this process is a copy that named its installation.
    pub in_copy: bool,
    /// Whether this program lies below a copy folder (with a marker or not).
    pub below_base: bool,
    /// Whether a relaunch started this process (its environment mark).
    pub relaunched: bool,
}

/// What the start does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Run the bundled runtime: no own runtime set.
    Bundled,
    /// This process is the copy of an own runtime: run on, never start another.
    InCopy,
    /// Start the copy's executable `exe` with this start's arguments and end.
    Relaunch {
        /// The copy's executable.
        exe: PathBuf,
        /// The distribution folder the setting names.
        source: String,
    },
    /// Run the bundled runtime; the own one at the setting's folder cannot start.
    Fallback(Fallback),
}

/// Why the own runtime at a folder did not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fallback {
    /// The folder the setting names.
    pub path: String,
    /// Why.
    pub reason: Reason,
}

/// The reasons an own runtime does not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The folder is no runtime of this version ([`Problem`]).
    Check(Problem),
    /// A file of the runtime cannot be read; the error's text.
    Unreadable(String),
    /// The person has not confirmed this folder, or a file of its runtime changed since.
    Unconfirmed,
    /// The copy could not be made; the error's text.
    Copy(String),
    /// The copy's executable did not start; the error's text.
    Start(String),
    /// This program cannot run a copy (`rbrowser-nosandbox.exe`, a platform without it).
    Unavailable,
    /// A running rBrowser holds the copy that would have to be replaced.
    InUse,
    /// This process was started by a relaunch and starts none itself.
    Loop,
    /// This program lies in a copy folder without a valid marker.
    Stray,
}

/// What the decision reads and does.
pub trait Effects {
    /// Checks the distribution at `root` against the pinned version (and, where the platform
    /// asks, who may write it).
    ///
    /// # Errors
    ///
    /// Why it is no runtime this rBrowser can start.
    fn check(&self, root: &Path) -> Result<Distribution, Problem>;
    /// The person's confirmation, when there is one.
    fn confirmation(&self) -> Option<Confirmation>;
    /// Brings the copy of `distribution`, confirmed with `manifest`, up to date; its executable.
    ///
    /// # Errors
    ///
    /// [`SyncError`].
    fn sync(&self, distribution: &Distribution, manifest: &str) -> Result<PathBuf, SyncError>;
}

/// The start's decision for `start`.
pub fn decide(start: Start<'_>, effects: &impl Effects) -> Decision {
    if start.in_copy {
        return Decision::InCopy;
    }
    let path = start.setting.trim();
    let fallback = |reason| {
        Decision::Fallback(Fallback {
            path: path.to_owned(),
            reason,
        })
    };
    if start.below_base {
        return fallback(Reason::Stray);
    }
    if path.is_empty() {
        return Decision::Bundled;
    }
    if !start.supported {
        return fallback(Reason::Unavailable);
    }
    if start.relaunched {
        return fallback(Reason::Loop);
    }
    let distribution = match effects.check(Path::new(path)) {
        Ok(distribution) => distribution,
        Err(problem) => return fallback(Reason::Check(problem)),
    };
    // Nothing is hashed for a folder nobody confirmed.
    let Some(confirmation) = effects.confirmation().filter(|found| found.names(path)) else {
        return fallback(Reason::Unconfirmed);
    };
    match effects.sync(&distribution, &confirmation.manifest) {
        Ok(exe) => Decision::Relaunch {
            exe,
            source: path.to_owned(),
        },
        Err(SyncError::Changed) => fallback(Reason::Unconfirmed),
        Err(SyncError::InUse) => fallback(Reason::InUse),
        Err(SyncError::Io(error)) => fallback(read_or_copy(&error)),
    }
}

/// A read error of the runtime, or a copy error.
fn read_or_copy(error: &io::Error) -> Reason {
    match error.kind() {
        io::ErrorKind::NotFound => Reason::Unreadable(error.to_string()),
        _ => Reason::Copy(error.to_string()),
    }
}

#[cfg(test)]
#[path = "decide_tests.rs"]
mod tests;
