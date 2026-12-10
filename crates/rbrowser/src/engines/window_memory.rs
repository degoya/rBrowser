//! Where the external windows go and where they were left (RB-100-63), the inputs of
//! `engines.external.placement`:
//!
//! - The screen: the main window and every monitor's work area, in DIP, as the window side
//!   measures them (`cef_app/external_screen.rs`, CEF's displays) when the main window opens,
//!   moves or is resized, and now and then for a monitor added or removed ([`set_screen`]). A
//!   window that starts later is placed on the last screen measured; without one (no main
//!   window yet, no display) the placement keeps its default, beside the main window.
//! - The remembered windows: the last window of each engine and breakpoint, kept per project
//!   ([`project_key`]) in `pop-out.json` beside the pop-outs' bounds (`crate::pop_out::store`)
//!   and handed over before the views of a project start (`Memory::follow`): the first ones
//!   and those of another project opened in the same window. The engines say nothing when
//!   the person moves a window, so every [`POLL`] the windows of their own are looked at
//!   (`track`); one the person moved - not the app - is written.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rb_engine::ViewId;
use rb_engine::external::{ExternalWindows, Screen};
use sha2::{Digest as _, Sha256};
use tokio::runtime::Handle;
use tokio::time::MissedTickBehavior;

use super::HostEngines;
use crate::cdp::lock;
use crate::pop_out::store;

/// How often the windows of their own are asked where they are.
pub const POLL: Duration = Duration::from_secs(2);

/// The screen last measured, for the external windows of a window that starts after it.
static SCREEN: Mutex<Option<Screen>> = Mutex::new(None);

/// The main window and the monitors as the window side measured them now: every external
/// window placed from here on (a start, `view.external.arrange`) goes by them.
pub fn set_screen(screen: Screen) {
    *lock(&SCREEN) = Some(screen.clone());
    let all: Vec<Arc<HostEngines>> = lock(super::registry())
        .iter()
        .map(|(_, engines)| engines.clone())
        .collect();
    for engines in all {
        engines.windows().set_screen(screen.clone());
    }
}

/// The short key of a project in `pop-out.json`: the first 8 bytes of the SHA-256 of its root,
/// in hex; `none` without a project. Each instance of rBrowser is one project, and the file is
/// shared, so every project keeps its windows apart.
pub fn project_key(root: Option<&Path>) -> String {
    root.map_or_else(
        || "none".to_owned(),
        |root| {
            let digest = Sha256::digest(root.to_string_lossy().as_bytes());
            rb_util::hex(digest.as_slice().get(..8).unwrap_or_default())
        },
    )
}

/// Hands `windows` the last screen measured before its first window starts.
pub(super) fn prime(windows: &ExternalWindows) {
    let screen = lock(&SCREEN).clone();
    if let Some(screen) = screen {
        windows.set_screen(screen);
    }
}

/// Which project's remembered windows a window's external windows hold, and the file they
/// come from (`pop-out.json`; `None` without a local folder).
pub(super) struct Memory {
    state: Option<PathBuf>,
    project: Mutex<Option<String>>,
}

impl Memory {
    pub(super) fn new(state: Option<&Path>) -> Self {
        Memory {
            state: state.map(Path::to_path_buf),
            project: Mutex::new(None),
        }
    }

    /// Hands `windows` the remembered windows of `project` unless they hold that project's
    /// already - before the views of the window's first project start, and before those of
    /// another project opened in it, whose breakpoints may bear the same names. Answers
    /// whether it did. Without a state file the old project's windows are dropped all the
    /// same.
    pub(super) fn follow(&self, windows: &ExternalWindows, project: &str) -> bool {
        let mut held = lock(&self.project);
        if held.as_deref() == Some(project) {
            return false;
        }
        let remembered = self
            .state
            .as_deref()
            .map(|path| store::external_windows(path, project))
            .unwrap_or_default();
        windows.set_remembered(remembered);
        *held = Some(project.to_owned());
        true
    }

    /// The project whose windows are held; `None` before the first [`Memory::follow`].
    pub(super) fn project(&self) -> Option<String> {
        lock(&self.project).clone()
    }

    /// Where the windows are kept.
    pub(super) fn state(&self) -> Option<PathBuf> {
        self.state.clone()
    }
}

/// Looks at `engines`' windows of their own every [`POLL`] while `engines` lives; a window the
/// person moved is kept under the project its window holds (`HostEngines::memory`). A window
/// asked into its cell is the app's doing, not the person's, and left alone - asked again
/// after each look.
pub(super) fn track(engines: &Arc<HostEngines>, runtime: &Handle) {
    let weak = Arc::downgrade(engines);
    runtime.spawn(async move {
        let mut every = tokio::time::interval(POLL);
        every.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            every.tick().await;
            let Some(engines) = weak.upgrade() else {
                return;
            };
            let Some(project) = engines.memory.project() else {
                continue;
            };
            let state = engines.memory.state();
            let windows = engines.windows().clone();
            let asked = engines.clone();
            drop(engines);
            let asked_in = move |view: ViewId| lock(&asked.embedding).requested.contains(&view);
            poll_and_keep(&windows, asked_in, state, &project).await;
        }
    });
}

/// One look: asks `windows`' windows of their own (but those `skip` names) where they are and
/// writes the moved ones to `state` under `project`, on a blocking thread. Answers how many
/// moved.
pub(super) async fn poll_and_keep<F>(
    windows: &ExternalWindows,
    skip: F,
    state: Option<PathBuf>,
    project: &str,
) -> usize
where
    F: Fn(ViewId) -> bool + Send + Sync,
{
    let moved = windows.poll_windows(skip).await;
    let count = moved.len();
    let Some(path) = state.filter(|_| count > 0) else {
        return count;
    };
    let project = project.to_owned();
    let written = tokio::task::spawn_blocking(move || {
        store::remember_external_and_save(&path, &project, &moved)
    })
    .await;
    match written {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, "the external windows' places were not saved"),
        Err(error) => tracing::warn!(%error, "saving the external windows' places stopped"),
    }
    count
}

#[cfg(test)]
#[path = "window_memory_tests.rs"]
mod tests;
