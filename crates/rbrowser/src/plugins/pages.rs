//! [`PluginPages`]: the plugins' page scripts in every view (RB-060-12). Each plugin gets an
//! isolated world of its own in each view's page session - `Runtime.addBinding` with the
//! world's name, `Page.addScriptToEvaluateOnNewDocument` with `worldName` and `runImmediately` -
//! like the sync agent (`crate::sync_agent`), and again after every attach (a reconnect, a
//! renderer that came back). The page sees neither the script nor the binding.
//!
//! A binding call is untrusted input: its session must be a view's, its context the plugin's
//! world, its payload at most 64 KiB (`rb_plugin_host::parse_page_payload`). A request goes to
//! the [`Inbox`] and its answer back into the calling context; an event goes to the panels; a
//! logged line (`l:`, RB-080-66) to the [`Inbox`] for rBrowser's log and console.
//!
//! RB-090-37: a plugin's scripts run only while it needs them. Its component says so in any
//! answer (`$pages`, [`PluginPages::deliver`]): `false` takes them out of every view as a switch
//! off would; a post to the pages, or `true`, injects them again everywhere, and the posts that
//! woke it wait until its script first calls the host. Without a verdict they always run. A
//! verdict older than the plugin's newest answer is dropped ([`PluginPages::stamp`]), and a
//! change of the trust or the project wakes every idle plugin ([`PluginPages::wake_all`]).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use async_trait::async_trait;
use rb_engine::ViewId;
use rb_plugin_host::{PageBridge, PageLog, post_message, receiver_call};
use serde_json::{Value, json};
use tokio::runtime::Handle;

use crate::cdp::{CdpRouter, lock};

/// Where the page scripts' messages go.
#[async_trait]
pub trait Inbox: Send + Sync {
    /// A request of plugin `plugin`'s page script in `view`: the answer for the page, or the
    /// code of why there is none.
    async fn request(&self, plugin: &str, view: ViewId, message: Value) -> Result<Value, String>;

    /// An event of plugin `plugin`'s page script in `view`, for its panels.
    fn emit(&self, plugin: &str, view: ViewId, message: Value);

    /// A line plugin `plugin`'s page script in `view` logged (RB-080-66): for rBrowser's log and
    /// console, never the page's.
    fn log(&self, plugin: &str, view: ViewId, line: PageLog);
}

#[path = "pages_state.rs"]
mod state;
use state::{Attached, PagePost, State};

#[path = "pages_events.rs"]
mod events;

#[path = "pages_sync.rs"]
mod browser_side;

/// The page scripts of every enabled plugin in every view.
pub struct PluginPages {
    me: Weak<PluginPages>,
    cdp: Arc<CdpRouter>,
    runtime: Handle,
    inbox: Weak<dyn Inbox>,
    state: Mutex<State>,
    /// One change of the browser side at a time (`pages_sync.rs`).
    apply: tokio::sync::Mutex<()>,
    /// The stamps of the components' answers ([`PluginPages::stamp`]).
    clock: AtomicU64,
}

impl PluginPages {
    /// The page scripts over `cdp`, their messages to `inbox`; follows the browser's events on
    /// `runtime`.
    pub fn new(cdp: Arc<CdpRouter>, runtime: Handle, inbox: Weak<dyn Inbox>) -> Arc<Self> {
        let pages = Arc::new_cyclic(|me| Self {
            me: me.clone(),
            cdp,
            runtime,
            inbox,
            state: Mutex::new(State::default()),
            apply: tokio::sync::Mutex::new(()),
            clock: AtomicU64::new(0),
        });
        pages.watch();
        pages
    }

    /// The plugins whose page scripts may run from now on. A plugin left out has its script
    /// removed from new documents and its running scripts stopped (`rbPlugin.onStop`); one added
    /// is injected into every view at once, its current document included - unless its
    /// component said it is not needed ([`PluginPages::deliver`]). A bridge is the one it was by
    /// identity: a plugin replaced by a live change (RB-092-06) brings a new bridge under the
    /// same id, so its old scripts stop and the new ones are injected.
    pub fn set_plugins(&self, plugins: Vec<Arc<PageBridge>>) {
        self.change(|state| state.set_enabled(plugins));
    }

    /// A stamp for an answer, taken when the component's call ended: of two verdicts the later
    /// stamp wins, whichever is delivered first.
    pub fn stamp(&self) -> u64 {
        self.clock.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// A component's answer for `plugin` (RB-090-37), stamped `at` ([`PluginPages::stamp`]): its
    /// verdict on its page scripts (`$pages`, `rb_plugin_host::split_pages`) and its posts to
    /// them. `false` takes the scripts out of every view, as a switch off would, and drops the
    /// posts; a post or `true` brings an idle plugin's scripts back into every view, and its
    /// posts wait for them. An answer older than the plugin's newest changes nothing.
    pub fn deliver(&self, plugin: &str, needed: Option<bool>, posts: Vec<PagePost>, at: u64) {
        let mut now = Vec::new();
        self.change(|state| now = state.answer(plugin, needed, posts, at));
        if now.is_empty() {
            return;
        }
        let Some(pages) = self.me.upgrade() else {
            return;
        };
        let plugin = plugin.to_owned();
        self.runtime.spawn(async move {
            for (view, message) in now {
                pages.post(&plugin, view, &message).await;
            }
        });
    }

    /// The trust or the project changed: every idle plugin's scripts go in again, and what its
    /// component said before is stale - its scripts ask it anew.
    pub fn wake_all(&self) {
        let at = self.stamp();
        self.change(|state| state.wake_all(at));
    }

    /// Applies `update` to the state; when the plugins that run changed, the sessions follow
    /// ([`PluginPages::reconcile`]).
    fn change(&self, update: impl FnOnce(&mut State)) {
        let changed = {
            let mut state = lock(&self.state);
            let before = state.plugins.clone();
            update(&mut state);
            before.len() != state.plugins.len()
                || before
                    .iter()
                    .zip(&state.plugins)
                    .any(|(old, new)| !Arc::ptr_eq(old, new))
        };
        if changed {
            self.spawn_reconcile();
        }
    }

    /// The plugins whose page scripts run now.
    pub fn plugins(&self) -> Vec<Arc<PageBridge>> {
        lock(&self.state).plugins.clone()
    }

    /// The page session of `view` is `session` (a first attach or a reconnect): the page script
    /// of every plugin that runs goes in. Older sessions of the view are forgotten; a session known
    /// already is left as it is.
    pub async fn attach(&self, view: ViewId, session: &str) {
        {
            let mut state = lock(&self.state);
            if state.sessions.contains_key(session) {
                return;
            }
            let older: Vec<String> = state
                .sessions
                .iter()
                .filter(|(other, attached)| attached.view == view && other.as_str() != session)
                .map(|(other, _)| other.clone())
                .collect();
            for older in older {
                state.drop_session(&older);
            }
            state.sessions.insert(
                session.to_owned(),
                Attached {
                    view,
                    scripts: HashMap::new(),
                },
            );
        }
        self.reconcile().await;
    }

    /// The session `view` has scripts in, if any.
    pub fn session_of(&self, view: ViewId) -> Option<String> {
        lock(&self.state)
            .sessions
            .iter()
            .find(|(_, attached)| attached.view == view)
            .map(|(session, _)| session.clone())
    }

    /// The view is gone.
    pub fn forget(&self, view: ViewId) {
        let mut state = lock(&self.state);
        let sessions: Vec<String> = state
            .sessions
            .iter()
            .filter(|(_, attached)| attached.view == view)
            .map(|(session, _)| session.clone())
            .collect();
        for session in sessions {
            state.drop_session(&session);
        }
    }

    /// Hands `message` to the `rbPlugin.on` listeners of `plugin`'s page scripts in `view`
    /// (every view for `None`).
    pub async fn post(&self, plugin: &str, view: Option<ViewId>, message: &Value) {
        let (receiver, targets) = {
            let state = lock(&self.state);
            let Some(bridge) = state.plugin(plugin) else {
                return;
            };
            (bridge.receiver.clone(), state.targets(plugin, view))
        };
        let expression = receiver_call(&receiver, &post_message(message));
        for (session, context) in targets {
            self.evaluate(&session, context, &expression).await;
        }
    }

    async fn evaluate(&self, session: &str, context: i64, expression: &str) {
        let params = json!({ "expression": expression, "contextId": context });
        if let Err(error) = self
            .cdp
            .call("Runtime.evaluate", params, Some(session))
            .await
        {
            tracing::debug!(%error, "a plugin's page script was not reached");
        }
    }
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "pages_demand_tests.rs"]
mod demand_tests;
