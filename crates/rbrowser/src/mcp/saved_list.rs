//! The saved scripts' list of Settings > Security & Privacy (RB-100-69): under `mcp.scripts.dir`
//! the page watches the list (`savedScripts`, the pages window's only -
//! `settings_window::guard`), and the core sends it at once and again whenever it changes - a
//! file added, changed or removed, code mode or the trust switched, a plugin tool taking a name
//! - until the page sends `unwatch`, a newer `watch` replaces it or [`WATCH_LEASE`] is over.
//!
//! The core looks once a [`REFRESH`], as the catalogue does for `tools/list`
//! ([`super::saved_scripts`]): the folder is polled, since a `\\wsl.localhost` share sends no file
//! events; the page itself never polls. The entries are those `script_tools({ saved: true })`
//! answers ([`rb_mcp::scripts::saved_list`]): names, paths and states, never a script's
//! description or schema, and in a workspace nobody trusted not the reason a file is invalid.
//! The page grants no trust and changes no file.

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use async_trait::async_trait;
use rb_ipc::{
    CoreToShell, SavedScriptEntry, SavedScriptState, SavedScriptsList, SavedScriptsRequest,
    ShellToCore, parse_request,
};
use rb_mcp::PluginToolInfo;
use rb_mcp::scripts::saved::SavedScripts;
use rb_mcp::scripts::saved_list::{Listed, State};
use rb_util::lock;
use tokio::task::AbortHandle;
use tokio::time::Instant;

use super::saved_files;
use super::saved_scripts::{self, REFRESH, SETTLE};
use crate::control::Core;
use crate::ipc::Failure;

/// How long a watch lasts without a new `watch`: a page that vanished without `unwatch` costs
/// a look a second at most this long. The page renews its watch every 5 minutes
/// (`ui/src/mcpsetup/scriptsWatch.ts`, `RENEW_MS`).
pub const WATCH_LEASE: Duration = Duration::from_secs(15 * 60);

/// The list of `saved` for the watch `request_id`: a name a core tool or one of `plugins` has is
/// a conflict; `dir` is `mcp.scripts.dir`, `bad_dir` whether it is no allowed folder.
#[must_use]
pub fn list(
    request_id: u32,
    saved: &SavedScripts,
    plugins: &[PluginToolInfo],
    dir: &str,
    bad_dir: bool,
) -> SavedScriptsList {
    SavedScriptsList {
        request_id,
        enabled: saved.enabled,
        trusted: saved.trusted,
        dir: dir.to_owned(),
        bad_dir,
        scripts: rb_mcp::scripts::saved_list::list(saved, plugins)
            .into_iter()
            .map(entry)
            .collect(),
    }
}

fn entry(listed: Listed) -> SavedScriptEntry {
    SavedScriptEntry {
        name: listed.name,
        path: listed.path,
        state: match listed.state {
            State::Offered => SavedScriptState::Offered,
            State::Disabled => SavedScriptState::Disabled,
            State::Untrusted => SavedScriptState::Untrusted,
            State::Invalid => SavedScriptState::Invalid,
            State::Conflict => SavedScriptState::Conflict,
        },
        reason: listed.reason,
        tool: listed.tool,
    }
}

/// Where a watch gets the list.
#[async_trait]
pub trait ListSource: Send + Sync + 'static {
    /// The list now for the watch `request_id`; `None` when there is none any more.
    async fn list(&self, request_id: u32) -> Option<SavedScriptsList>;
}

/// Sends the list of `source` with `send` at once and again whenever it differs from the last
/// one sent, looking once a [`REFRESH`], until `lease` is over or `source` has none.
pub async fn watch(
    source: Arc<dyn ListSource>,
    request_id: u32,
    lease: Duration,
    send: impl Fn(SavedScriptsList) + Send + 'static,
) {
    let until = Instant::now() + lease;
    let mut sent: Option<SavedScriptsList> = None;
    while Instant::now() < until {
        let Some(list) = source.list(request_id).await else {
            return;
        };
        if sent.as_ref() != Some(&list) {
            send(list.clone());
            sent = Some(list);
        }
        tokio::time::sleep(REFRESH).await;
    }
}

/// The one watch of the process: the pages window is one.
#[derive(Default)]
pub struct Slot {
    current: Mutex<Option<(u32, AbortHandle)>>,
}

impl Slot {
    /// No watch.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            current: Mutex::new(None),
        }
    }

    /// `task` watches for `request_id`; the watch before it ends.
    pub fn start(&self, request_id: u32, task: AbortHandle) {
        if let Some((_, old)) = lock(&self.current).replace((request_id, task)) {
            old.abort();
        }
    }

    /// Ends the watch of `request_id`, when it is the current one.
    pub fn stop(&self, request_id: u32) {
        let mut current = lock(&self.current);
        if current.as_ref().is_some_and(|(id, _)| *id == request_id)
            && let Some((_, task)) = current.take()
        {
            task.abort();
        }
    }
}

static SLOT: Slot = Slot::new();

/// The list of the open project of a core.
struct CoreSource {
    core: Weak<Core>,
}

#[async_trait]
impl ListSource for CoreSource {
    async fn list(&self, request_id: u32) -> Option<SavedScriptsList> {
        let core = self.core.upgrade()?;
        // The settings, the trust store's place, the plugin tools and the folder's links are
        // looked up on the blocking pool, as rb-mcp reads its backend; `settled` looks at the
        // folder there too, so this worker only awaits the scan's end.
        let (inputs, plugins, bad_dir) = tokio::task::spawn_blocking(move || {
            let inputs = saved_scripts::inputs(&core);
            let plugins = crate::plugins::mcp::tools(&core);
            let bad_dir = inputs
                .root
                .as_deref()
                .is_some_and(|root| saved_files::scripts_dir(root, &inputs.dir).is_err());
            (inputs, plugins, bad_dir)
        })
        .await
        .ok()?;
        let catalogue = saved_scripts::catalogue();
        catalogue.settled(inputs.clone(), SETTLE).await;
        Some(list(
            request_id,
            &catalogue.scripts(),
            &plugins,
            &inputs.dir,
            bad_dir,
        ))
    }
}

/// Whether `request` is the saved scripts' list's: the pages window's only.
#[must_use]
pub fn is_request(request: &str) -> bool {
    matches!(parse_request(request), Ok(ShellToCore::SavedScripts { .. }))
}

/// Answers `savedScripts` with `ack` and starts or ends the watch; `None` for any other message.
pub fn ipc(core: &Core, message: &ShellToCore) -> Option<Result<CoreToShell, Failure>> {
    let ShellToCore::SavedScripts { request } = message else {
        return None;
    };
    let Some(core) = core.arc() else {
        return Some(Err(crate::ipc::window_closed()));
    };
    match *request {
        SavedScriptsRequest::Watch { request_id } => {
            let me = Arc::downgrade(&core);
            let source = Arc::new(CoreSource { core: me.clone() });
            let send = move |answer: SavedScriptsList| {
                if let Some(core) = me.upgrade() {
                    core.send(&CoreToShell::SavedScripts { answer });
                }
            };
            let task = core
                .runtime()
                .spawn(watch(source, request_id, WATCH_LEASE, send));
            SLOT.start(request_id, task.abort_handle());
        }
        SavedScriptsRequest::Unwatch { request_id } => SLOT.stop(request_id),
    }
    Some(Ok(CoreToShell::Ack))
}

#[cfg(test)]
#[path = "saved_list_tests.rs"]
mod tests;
