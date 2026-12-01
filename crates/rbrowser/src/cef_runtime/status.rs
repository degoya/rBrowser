//! Which CEF runtime this process runs (RB-100-11), recorded once by the start before CEF
//! initialises: the bundled one, the person's own (from its copy), or the bundled one because
//! the own one could not start - which the core says in a notice once the shell is there,
//! naming the reason and the expected version. About, `app_info` and the diagnostics' versions
//! name the runtime that runs.

use std::path::PathBuf;
use std::sync::OnceLock;

use rb_ipc::{CefRuntimeProblem, CoreToShell, Notification, NotificationLevel};

use super::SETTING_KEY;
use super::check::Problem;
use super::decide::{Fallback, Reason};

/// The runtime this process runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Running {
    /// The bundled runtime, no own one set.
    Bundled,
    /// The person's own runtime, from its copy.
    Own {
        /// The distribution folder the setting names.
        source: String,
        /// The copy's folder.
        copy: PathBuf,
    },
    /// The bundled runtime, because the own one could not start.
    Refused(Fallback),
}

/// What the start recorded.
static RUNNING: OnceLock<Running> = OnceLock::new();

/// Records the runtime this process runs; only the first call counts.
pub fn record(running: Running) {
    let _ = RUNNING.set(running);
}

/// The runtime this process runs; the bundled one when the start recorded nothing (a test, the
/// plain executable).
#[must_use]
pub fn current() -> Running {
    RUNNING.get().cloned().unwrap_or(Running::Bundled)
}

/// The notice of a start whose own runtime did not start; `None` otherwise.
#[must_use]
pub fn notification() -> Option<CoreToShell> {
    notification_of(&current(), super::EXPECTED_VERSION)
}

/// [`notification`] for `running`, with the version `expected` this rBrowser is built for.
#[must_use]
pub fn notification_of(running: &Running, expected: &str) -> Option<CoreToShell> {
    let Running::Refused(fallback) = running else {
        return None;
    };
    let (notice, _) = keys(&fallback.reason);
    let problem = problem_of(&fallback.reason, &fallback.path, expected);
    Some(CoreToShell::Notification(Notification {
        level: NotificationLevel::Warning,
        message_key: notice.to_owned(),
        args: problem.args,
        settings_key: Some(SETTING_KEY.to_owned()),
    }))
}

/// The settings' text of `reason` for the folder `path`: its key and arguments (`path`,
/// `expected`, and `found`, `arch`, `file` or `error` where the reason has them).
#[must_use]
pub fn problem_of(reason: &Reason, path: &str, expected: &str) -> CefRuntimeProblem {
    let (_, key) = keys(reason);
    let mut args = vec![("path", path), ("expected", expected)];
    match reason {
        Reason::Check(Problem::Version { found }) => args.push(("found", found.as_str())),
        Reason::Check(Problem::Missing { file }) => args.push(("file", file.as_str())),
        Reason::Check(Problem::Writable { path: folder }) => args.push(("folder", folder.as_str())),
        Reason::Check(Problem::Architecture { found, running }) => {
            args.push(("found", found.as_str()));
            args.push(("arch", running.as_str()));
        }
        Reason::Unreadable(error) | Reason::Copy(error) | Reason::Start(error) => {
            args.push(("error", error.as_str()));
        }
        Reason::Check(Problem::NotAFolder | Problem::NoVersion)
        | Reason::Unconfirmed
        | Reason::Unavailable
        | Reason::InUse
        | Reason::Loop
        | Reason::Stray => {}
    }
    CefRuntimeProblem::new(key, &args)
}

/// The i18n keys of `reason`: the start's notice and the settings' problem.
#[must_use]
pub fn keys(reason: &Reason) -> (&'static str, &'static str) {
    match reason {
        Reason::Check(Problem::NotAFolder) => (
            "cefruntime.notice.not_a_folder",
            "cefruntime.problem.not_a_folder",
        ),
        Reason::Check(Problem::NoVersion) => (
            "cefruntime.notice.no_version",
            "cefruntime.problem.no_version",
        ),
        Reason::Check(Problem::Version { .. }) => {
            ("cefruntime.notice.version", "cefruntime.problem.version")
        }
        Reason::Check(Problem::Missing { .. }) => {
            ("cefruntime.notice.missing", "cefruntime.problem.missing")
        }
        Reason::Check(Problem::Architecture { .. }) => (
            "cefruntime.notice.architecture",
            "cefruntime.problem.architecture",
        ),
        Reason::Unreadable(_) => (
            "cefruntime.notice.unreadable",
            "cefruntime.problem.unreadable",
        ),
        Reason::Unconfirmed => (
            "cefruntime.notice.unconfirmed",
            "cefruntime.problem.unconfirmed",
        ),
        Reason::Copy(_) => (
            "cefruntime.notice.copy_failed",
            "cefruntime.problem.copy_failed",
        ),
        Reason::Start(_) => (
            "cefruntime.notice.start_failed",
            "cefruntime.problem.start_failed",
        ),
        Reason::Check(Problem::Writable { .. }) => {
            ("cefruntime.notice.writable", "cefruntime.problem.writable")
        }
        Reason::Unavailable => (
            "cefruntime.notice.unavailable",
            "cefruntime.problem.unavailable",
        ),
        Reason::InUse => ("cefruntime.notice.in_use", "cefruntime.problem.in_use"),
        Reason::Loop => ("cefruntime.notice.loop", "cefruntime.problem.loop"),
        Reason::Stray => ("cefruntime.notice.stray", "cefruntime.problem.stray"),
    }
}

/// The runtime as the diagnostics' `versions.json` names it: `bundled`, `own: <folder> (copy
/// <folder>)`, or `bundled (own runtime <folder> not started: <reason>)`.
#[must_use]
pub fn describe(running: &Running) -> String {
    match running {
        Running::Bundled => "bundled".to_owned(),
        Running::Own { source, copy } => format!("own: {source} (copy {})", copy.display()),
        Running::Refused(fallback) => format!(
            "bundled (own runtime {} not started: {})",
            fallback.path,
            reason_text(&fallback.reason)
        ),
    }
}

/// The distribution folder of the own runtime that runs; `None` for the bundled one.
#[must_use]
pub fn own_source(running: &Running) -> Option<String> {
    match running {
        Running::Own { source, .. } => Some(source.clone()),
        Running::Bundled | Running::Refused(_) => None,
    }
}

/// `reason` in a few English words, for the diagnostics.
fn reason_text(reason: &Reason) -> String {
    match reason {
        Reason::Check(Problem::NotAFolder) => "not a folder".to_owned(),
        Reason::Check(Problem::NoVersion) => "no CEF version in include/cef_version.h".to_owned(),
        Reason::Check(Problem::Version { found }) => format!("CEF {found}"),
        Reason::Check(Problem::Missing { file }) => format!("{file} missing"),
        Reason::Check(Problem::Architecture { found, running }) => {
            format!("built for {found}, this Mac is {running}")
        }
        Reason::Unreadable(error) => format!("CEF library unreadable: {error}"),
        Reason::Unconfirmed => "not confirmed".to_owned(),
        Reason::Copy(error) => format!("copy failed: {error}"),
        Reason::Start(error) => format!("start failed: {error}"),
        Reason::Check(Problem::Writable { path }) => format!("{path} writable by others"),
        Reason::Unavailable => "not available to this program".to_owned(),
        Reason::InUse => "its copy is in use".to_owned(),
        Reason::Loop => "started by a relaunch".to_owned(),
        Reason::Stray => "runs from a copy folder without its marker".to_owned(),
    }
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
