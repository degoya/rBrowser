//! Settings > Engines > Chromium's own CEF runtime (RB-100-11): the pages window asks
//! `getCefRuntime` for what it shows under the setting - the runtime that runs, the setting's
//! folder, why it cannot start or the SHA-256 of its library and whether that is confirmed - and
//! the person confirms with `confirmCefRuntime`, which names the folder and the SHA-256 the
//! window showed. The confirmation is kept only when both are still the setting's folder and its
//! library's hash, and the folder passes the check. Only the pages window may send either
//! (`settings_window::guard`); MCP has no tool for it, and `settings_set` refuses the key
//! (`x-protected`): a foreign DLL runs inside rBrowser, which is the person's decision. Both read
//! a library of hundreds of megabytes, so they run off the UI thread ([`dispatch_off_thread`]).

use std::io;
use std::path::Path;

use rb_ipc::{CefRuntimeKind, CefRuntimeState, CoreToShell, IpcErrorCode, ShellToCore};

use super::check::{self, Distribution, Problem};
use super::confirm::{self, Confirmation};
use super::decide::Reason;
use super::layout::Platform;
use super::status::{self, Running};
use super::{EXPECTED_VERSION, perms, start};
use super::{copy, sync};
use crate::control::Core;
use crate::ipc::Failure;

/// What one look at the own runtime takes.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    /// The setting's value.
    pub setting: &'a str,
    /// The runtime this process runs.
    pub running: &'a Running,
    /// `<local>/cef-runtime`, where the confirmation is kept.
    pub base: Option<&'a Path>,
    /// The platform this build starts an own runtime on; `None` where it cannot.
    pub platform: Option<Platform>,
    /// The CEF version this rBrowser is built for.
    pub expected: &'a str,
    /// The SHA-256 of a file.
    pub hash: &'a dyn Fn(&Path) -> io::Result<String>,
    /// Who may write the folder (`super::perms`; nothing on Windows).
    pub guard: &'a dyn Fn(&Path) -> Result<(), Problem>,
}

/// Why a confirmation was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// This build cannot start an own runtime.
    Unsupported,
    /// The folder confirmed is not the setting's (it changed meanwhile).
    NotTheSetting,
    /// The folder fails the check.
    Invalid,
    /// The library's SHA-256 is no longer the one shown.
    Changed,
    /// The confirmation could not be kept; the error's text.
    Unsaved(String),
}

/// The state the settings show for `look`.
#[must_use]
pub fn state_for(look: &Look<'_>) -> CefRuntimeState {
    let path = look.setting.trim();
    let mut state = CefRuntimeState {
        supported: look.platform.is_some(),
        expected: look.expected.to_owned(),
        running: match look.running {
            Running::Own { .. } => CefRuntimeKind::Own,
            Running::Bundled | Running::Refused(_) => CefRuntimeKind::Bundled,
        },
        running_path: status::own_source(look.running),
        path: (!path.is_empty()).then(|| path.to_owned()),
        problem: None,
        sha256: None,
        confirmed: false,
    };
    let Some(platform) = look.platform.filter(|_| !path.is_empty()) else {
        return state;
    };
    match checked(look, platform) {
        Err(reason) => {
            state.problem = Some(status::problem_of(&reason, path, look.expected));
        }
        Ok((_, sha256)) => {
            state.confirmed = look
                .base
                .and_then(confirm::load)
                .is_some_and(|confirmation| confirmation.shows(path, &sha256));
            state.sha256 = Some(sha256);
        }
    }
    state
}

/// Keeps the person's confirmation of the folder `path` with a library of `sha256`, when both
/// are still what `look` finds, bound to the manifest of every file the copy will take; the
/// state after it.
///
/// # Errors
///
/// The [`Refusal`].
pub fn confirm_for(look: &Look<'_>, path: &str, sha256: &str) -> Result<CefRuntimeState, Refusal> {
    let platform = look.platform.ok_or(Refusal::Unsupported)?;
    let setting = look.setting.trim();
    if setting.is_empty() || !confirm::same_folder(setting, path) {
        return Err(Refusal::NotTheSetting);
    }
    let (distribution, actual) = checked(look, platform).map_err(|_| Refusal::Invalid)?;
    if !actual.eq_ignore_ascii_case(sha256.trim()) {
        return Err(Refusal::Changed);
    }
    let items =
        copy::runtime_items(&distribution, platform.layout()).map_err(|_| Refusal::Invalid)?;
    let manifest = sync::entries(&items, &[], look.hash)
        .map(|entries| sync::digest(&entries))
        .map_err(|_| Refusal::Changed)?;
    let base = look
        .base
        .ok_or_else(|| Refusal::Unsaved("no local folder".to_owned()))?;
    confirm::save(base, &Confirmation::new(setting, &actual, &manifest))
        .map_err(|error| Refusal::Unsaved(error.to_string()))?;
    Ok(state_for(look))
}

/// The setting's folder and its library's SHA-256, once it passed the check and the guard.
fn checked(look: &Look<'_>, platform: Platform) -> Result<(Distribution, String), Reason> {
    let root = Path::new(look.setting.trim());
    let distribution = check::check(root, look.expected, platform).map_err(Reason::Check)?;
    (look.guard)(root).map_err(Reason::Check)?;
    let sha256 = (look.hash)(&distribution.library)
        .map_err(|error| Reason::Unreadable(error.to_string()))?;
    Ok((distribution, sha256))
}

/// Whether `message` is one of this module's: `getCefRuntime`, `confirmCefRuntime`.
#[must_use]
pub fn is_request(message: &ShellToCore) -> bool {
    matches!(
        message,
        ShellToCore::GetCefRuntime | ShellToCore::ConfirmCefRuntime { .. }
    )
}

/// [`is_request`] for the request's text, for the guard of who may send it.
#[must_use]
pub fn is_request_text(request: &str) -> bool {
    rb_ipc::parse_request(request).is_ok_and(|message| is_request(&message))
}

/// Answers `message` (see [`is_request`]) on a blocking thread of the core's runtime.
pub fn dispatch_off_thread(
    core: &Core,
    message: ShellToCore,
    reply: impl FnOnce(Result<CoreToShell, Failure>) + Send + 'static,
) {
    let Some(core) = core.arc() else {
        reply(Err(crate::ipc::window_closed()));
        return;
    };
    let runtime = core.runtime().clone();
    runtime.spawn_blocking(move || reply(answer(&core, &message)));
}

/// The answer to `message` for `core`'s user settings.
fn answer(core: &Core, message: &ShellToCore) -> Result<CoreToShell, Failure> {
    let setting = core.user_settings().engines.chromium.own_runtime;
    let running = status::current();
    let base = start::base_dir();
    let look = Look {
        setting: &setting,
        running: &running,
        base: base.as_deref(),
        platform: start::platform(),
        expected: EXPECTED_VERSION,
        hash: &confirm::sha256_cached,
        guard: &|root: &Path| perms::check_source(root, rb_config::local_dir().as_deref()),
    };
    match message {
        ShellToCore::GetCefRuntime => Ok(CoreToShell::CefRuntime(state_for(&look))),
        ShellToCore::ConfirmCefRuntime { path, sha256 } => match confirm_for(&look, path, sha256) {
            Ok(state) => {
                tracing::info!(path = %path, "the person confirmed an own CEF runtime");
                Ok(CoreToShell::CefRuntime(state))
            }
            Err(refusal) => Err((
                IpcErrorCode::BadRequest,
                format!("the own CEF runtime was not confirmed: {refusal:?}"),
            )),
        },
        _ => Err((
            IpcErrorCode::BadRequest,
            "no own CEF runtime request".to_owned(),
        )),
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
