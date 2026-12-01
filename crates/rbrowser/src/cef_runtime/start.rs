//! The start's side of an own CEF runtime (RB-100-11), shared by every platform; the platform's
//! own work - the copy, signing, starting it - is `super::os` (the seam: `platform`, `sync`,
//! `relaunch`, `hold`).
//!
//! 1. [`adopt_installation`], first thing in the browser process: a process started from a copy
//!    (its marker in a folder directly in `<local>/cef-runtime/`, compared as canonical paths)
//!    names its installation (`rb_util::program`), so the user settings, the portable mode,
//!    `ui/`, the plugins, Node, the sidecar and the MCP bridge are the installation's; it holds
//!    the copy shared (`<copy>.run`: never replaced or removed while it runs) and, on Windows,
//!    the installation's library, and records the own runtime.
//! 2. [`before_runtime`], before CEF loads or initialises: [`super::decide::decide`] with the
//!    real effects; the copy is started in this process's stead with the mark
//!    [`MARK_ENV`]`=copy` (`Some(exit code)`), or the bundled runtime runs on and
//!    [`super::status`] keeps why. A copy started directly checks that it is still current
//!    ([`super::in_copy`]) and otherwise starts the installation (`=back`).
//!
//! Loops are ruled out three ways: a program below a copy folder never makes or starts a copy;
//! a process a relaunch started (`=copy`) never relaunches; a copy sent back never goes back
//! again when the installation just started it.
//!
//! Windows calls [`before_cef`] after the hand-over to a running instance and the update
//! recovery; macOS calls [`before_framework`] before the bundled framework loads; Linux calls
//! [`before_cef`] too. Before an `exec`, the log is flushed.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use rb_config::UserSettings;
use rb_process::NoConsoleWindow as _;

use super::check::{self, Distribution, Problem};
use super::confirm::{self, Confirmation};
use super::copy;
use super::decide::{Decision, Effects, Fallback, Reason, Start, decide};
use super::layout::Platform;
use super::os;
use super::status::{self, Running};
use super::sync::{self, SyncError};
use super::{EXPECTED_VERSION, RUNTIME_DIR, in_copy, perms};

/// The environment mark of a relaunch: `copy` on the copy the installation started, `back` on
/// the installation a stale copy started. rBrowser's own starts of itself remove it
/// (`crate::restart`, `crate::instance::recent`).
pub const MARK_ENV: &str = rb_util::program::RELAUNCH_MARK_ENV;
/// [`MARK_ENV`] on the copy the installation started.
const MARK_COPY: &str = "copy";
/// [`MARK_ENV`] on the installation a stale copy started.
const MARK_BACK: &str = "back";

/// Whether this program can run a copy, as the start found it (`rbrowser-nosandbox.exe` cannot).
static AVAILABLE: OnceLock<bool> = OnceLock::new();
/// This process's share of the copy it runs from.
static RUN_LOCK: OnceLock<File> = OnceLock::new();

/// Where the copies and the confirmation live: `<local>/cef-runtime`.
#[must_use]
pub fn base_dir() -> Option<PathBuf> {
    rb_config::local_dir().map(|dir| dir.join(RUNTIME_DIR))
}

/// The platform this program starts an own runtime on: Windows x64 (from `rbrowser.exe` only),
/// macOS and Linux x64; `None` elsewhere.
#[must_use]
pub fn platform() -> Option<Platform> {
    os::platform().filter(|_| AVAILABLE.get().copied().unwrap_or(true))
}

/// First thing in the browser process: when it runs from a copy, names the installation, holds
/// the copy, and records the own runtime. Does nothing for the installation itself, or for a
/// marker outside `<local>/cef-runtime/` (a stray file never moves the program folder).
pub fn adopt_installation() {
    let Some(dir) = std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(copy::marker_dir_of)
    else {
        return;
    };
    let Some(marker) = copy::read_marker(&dir) else {
        return;
    };
    if !copy::is_copy_dir(&dir, &copy_bases(&marker.program)) {
        return;
    }
    if !rb_util::program::set_installed(marker.program.clone()) {
        return;
    }
    if let Ok(file) = sync::lock_file(&sync::sibling(&copy::canonical(&dir), "run"))
        && file.lock_shared().is_ok()
    {
        let _ = RUN_LOCK.set(file);
    }
    os::hold(&marker.program);
    status::record(Running::Own {
        source: marker.source,
        copy: dir,
    });
}

/// Windows and Linux (macOS decided before its framework loaded): the decision for the user
/// settings `user`, after the hand-over and the update recovery. On Windows only `bootstrap.exe`'s
/// start (`sandboxed`) can run a copy. `log` is flushed before an `exec`. `Some(exit code)` when
/// this process ends because the copy (or the installation) runs.
pub fn before_cef(
    user: &UserSettings,
    sandboxed: bool,
    log: &mut Option<rb_diag::LogGuard>,
) -> Option<i32> {
    let code = if cfg!(target_os = "macos") {
        None
    } else {
        let available = !cfg!(windows) || sandboxed;
        before_runtime(&user.engines.chromium.own_runtime, available, log)
    };
    tracing::info!(runtime = %status::describe(&status::current()), "the CEF runtime");
    code
}

/// macOS, before the bundled framework loads: a start that opens the window (no subcommand,
/// arguments that parse) runs the copy of a confirmed own runtime in this process's stead.
#[must_use]
pub fn before_framework() -> Option<i32> {
    use clap::Parser as _;
    adopt_installation();
    let args = crate::bundle::without_process_serial(std::env::args_os());
    let cli = crate::cli::Cli::try_parse_from(args).ok()?;
    if cli.command.is_some() {
        return None;
    }
    let user = crate::control::settings::load_user();
    before_runtime(&user.settings.engines.chromium.own_runtime, true, &mut None)
}

/// The decision for the setting's value `setting` where this program can run a copy
/// (`available`); `Some(exit code)` when this process ends because the copy (or the
/// installation) runs.
pub fn before_runtime(
    setting: &str,
    available: bool,
    log: &mut Option<rb_diag::LogGuard>,
) -> Option<i32> {
    let mark = std::env::var(MARK_ENV).ok();
    let relaunched = mark.as_deref() == Some(MARK_COPY);
    let in_copy = rb_util::program::runs_from_copy();
    let platform = os::platform();
    let _ = AVAILABLE.set(available);
    let below_base = !in_copy
        && std::env::current_exe()
            .ok()
            .is_some_and(|exe| copy::is_below_base(&exe, &copy_bases(&exe)));
    let start = Start {
        setting,
        supported: platform.is_some() && available,
        in_copy,
        below_base,
        relaunched,
    };
    let effects = Real {
        platform,
        base: base_dir(),
        program: rb_util::program::exe(),
    };
    match decide(start, &effects) {
        Decision::Bundled => {
            status::record(Running::Bundled);
            None
        }
        Decision::InCopy => back_if_stale(setting, relaunched, log),
        Decision::Relaunch { exe, source } => {
            tracing::info!(exe = %exe.display(), "starting the own CEF runtime's copy");
            match relaunch(&exe, MARK_COPY, log) {
                Ok(()) => Some(0),
                Err(error) => {
                    refused(Fallback {
                        path: source,
                        reason: Reason::Start(error),
                    });
                    None
                }
            }
        }
        Decision::Fallback(fallback) => {
            refused(fallback);
            None
        }
    }
}

/// A copy started directly: runs on while it is current ([`in_copy::is_current`]), else starts
/// the installation, which decides again - unless the installation just started this copy.
fn back_if_stale(
    setting: &str,
    relaunched: bool,
    log: &mut Option<rb_diag::LogGuard>,
) -> Option<i32> {
    let Running::Own { source, copy: dir } = status::current() else {
        return None;
    };
    let installed = rb_util::program::exe()?;
    let state = sync::read_state(&dir);
    let origin = copy::marker_dir_of(&installed)?;
    let now = state
        .as_ref()
        .map(|state| in_copy::program_now(state, &origin))
        .unwrap_or_default();
    let confirmation = base_dir().as_deref().and_then(confirm::load);
    if in_copy::is_current(
        setting,
        &source,
        confirmation.as_ref(),
        state.as_ref(),
        &now,
    ) {
        return None;
    }
    if relaunched {
        tracing::warn!(
            "the own CEF runtime's copy is not current although the installation just started it; it runs on"
        );
        return None;
    }
    tracing::info!("the own CEF runtime's copy is not current; the installation starts instead");
    match relaunch(&installed, MARK_BACK, log) {
        Ok(()) => Some(0),
        Err(error) => {
            tracing::warn!(%error, "the installation did not start; the copy runs on");
            None
        }
    }
}

/// Starts `exe` with this start's arguments and the mark `mark` in this process's stead, the log
/// flushed first where that replaces this process; the error's text when it did not start.
fn relaunch(exe: &Path, mark: &str, log: &mut Option<rb_diag::LogGuard>) -> Result<(), String> {
    let mut command = Command::new(exe);
    command
        .args(std::env::args_os().skip(1))
        .env(MARK_ENV, mark)
        .no_console_window();
    if os::REPLACES_PROCESS {
        drop(log.take());
    }
    os::relaunch(&mut command).map_err(|error| {
        eprintln!("rbrowser: {} did not start: {error}", exe.display());
        error.to_string()
    })
}

/// Records and logs an own runtime that did not start.
fn refused(fallback: Fallback) {
    tracing::warn!(
        path = %fallback.path,
        reason = ?fallback.reason,
        expected = EXPECTED_VERSION,
        "the own CEF runtime does not start; the bundled one runs"
    );
    status::record(Running::Refused(fallback));
}

/// The folders a copy may lie in for the installation of `program`: `cef-runtime` of the local
/// folder, installed or portable.
fn copy_bases(program: &Path) -> Vec<PathBuf> {
    let installed = rb_config::local_dir_for(cfg!(windows), None, |name| std::env::var_os(name));
    let portable = rb_config::portable_root_for(Some(program)).and_then(|root| {
        rb_config::local_dir_for(cfg!(windows), Some(root), |name| std::env::var_os(name))
    });
    [installed, portable]
        .into_iter()
        .flatten()
        .map(|dir| dir.join(RUNTIME_DIR))
        .collect()
}

/// The start's real effects on `platform`.
struct Real {
    platform: Option<Platform>,
    base: Option<PathBuf>,
    program: Option<PathBuf>,
}

impl Effects for Real {
    fn check(&self, root: &Path) -> Result<Distribution, Problem> {
        let platform = self.platform.ok_or(Problem::NotAFolder)?;
        let distribution = check::check(root, EXPECTED_VERSION, platform)?;
        perms::check_source(root, rb_config::local_dir().as_deref())?;
        Ok(distribution)
    }

    fn confirmation(&self) -> Option<Confirmation> {
        confirm::load(self.base.as_deref()?)
    }

    fn sync(&self, distribution: &Distribution, manifest: &str) -> Result<PathBuf, SyncError> {
        let base = self
            .base
            .as_deref()
            .ok_or_else(|| std::io::Error::other("no local folder"))?;
        let program = self
            .program
            .as_deref()
            .ok_or_else(|| std::io::Error::other("the program's path is unknown"))?;
        let synced = os::sync(distribution, manifest, program, base)?;
        if synced.copied > 0 {
            tracing::info!(files = synced.copied, "the own CEF runtime's copy was made");
        }
        Ok(synced.exe)
    }
}
