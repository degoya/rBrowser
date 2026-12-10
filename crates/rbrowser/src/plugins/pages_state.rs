//! What [`super::PluginPages`] knows: the plugins whose page scripts may run and those whose
//! component said they are not needed now (RB-090-37), the views' page sessions, the contexts of
//! the plugins' worlds, and the posts that woke a plugin, held until its script listens. What
//! each session should hold is [`State::plan`]: the browser side follows it, one change at a time
//! (`pages_sync.rs`). A verdict older than the plugin's newest answer that changed anything is
//! dropped (code review of wave 100-w12).

use std::collections::HashMap;
use std::sync::Arc;

use rb_engine::ViewId;
use rb_plugin_host::{MAX_POSTS, PageBridge};
use serde_json::Value;

/// A view's page session and the script each plugin has in it.
#[derive(Clone, Debug)]
pub(super) struct Attached {
    pub(super) view: ViewId,
    /// Plugin id to the script injected for it.
    pub(super) scripts: HashMap<String, Injected>,
}

/// A plugin's script in a session: the bridge it came from and its
/// `Page.addScriptToEvaluateOnNewDocument` identifier.
#[derive(Clone, Debug)]
pub(super) struct Injected {
    pub(super) bridge: Arc<PageBridge>,
    pub(super) identifier: String,
}

/// What a session lacks and holds too much of: the scripts to take out, the bridges to inject.
#[derive(Debug)]
pub(super) struct Plan {
    pub(super) view: ViewId,
    pub(super) stale: Vec<Injected>,
    pub(super) missing: Vec<Arc<PageBridge>>,
}

/// A post for the pages: the view it is for (every view for `None`) and its message.
pub type PagePost = (Option<ViewId>, Value);

#[derive(Default)]
pub(super) struct State {
    /// The plugins whose page scripts may run (`PluginPages::set_plugins`).
    pub(super) enabled: Vec<Arc<PageBridge>>,
    /// Those of them whose component said their page scripts are not needed now; a bridge by
    /// identity, so a plugin replaced by a live change is needed again.
    pub(super) idle: Vec<Arc<PageBridge>>,
    /// The plugins whose page scripts run: `enabled` without `idle`.
    pub(super) plugins: Vec<Arc<PageBridge>>,
    pub(super) sessions: HashMap<String, Attached>,
    /// The contexts of the plugins' worlds: (session, context id) to plugin id.
    pub(super) contexts: HashMap<(String, i64), String>,
    /// The posts that woke an idle plugin, by (session, plugin id): its script was not there
    /// to get them. They go to the context of its first call to the host in that session.
    pub(super) waiting: HashMap<(String, String), Vec<Value>>,
    /// By plugin id, the stamp of its newest answer that changed anything here (a verdict, a
    /// post to the pages) or of the last wake of every plugin: an older verdict is stale.
    pub(super) newest: HashMap<String, u64>,
}

impl State {
    pub(super) fn plugin(&self, id: &str) -> Option<Arc<PageBridge>> {
        self.plugins
            .iter()
            .find(|bridge| bridge.plugin_id == id)
            .cloned()
    }

    pub(super) fn drop_session(&mut self, session: &str) {
        self.sessions.remove(session);
        self.contexts.retain(|(owner, _), _| owner != session);
        self.waiting.retain(|(owner, _), _| owner != session);
    }

    /// The contexts of `plugin`'s world in the sessions of `view` (every view for `None`).
    pub(super) fn targets(&self, plugin: &str, view: Option<ViewId>) -> Vec<(String, i64)> {
        self.contexts
            .iter()
            .filter(|((session, _), owner)| {
                owner.as_str() == plugin
                    && self
                        .sessions
                        .get(session)
                        .is_some_and(|attached| view.is_none_or(|view| attached.view == view))
            })
            .map(|((session, context), _)| (session.clone(), *context))
            .collect()
    }

    /// The plugins whose page scripts may run from now on; one no longer among them is no
    /// longer idle, and its held posts go.
    pub(super) fn set_enabled(&mut self, enabled: Vec<Arc<PageBridge>>) {
        self.idle
            .retain(|idle| enabled.iter().any(|bridge| Arc::ptr_eq(bridge, idle)));
        self.enabled = enabled;
        self.refresh();
    }

    /// A component's answer for `plugin`, stamped `at` when its call ended: its verdict on its
    /// page scripts (`$pages`) and its posts to them. `false` makes the plugin idle and drops the
    /// posts; a `true` or a post wakes an idle plugin, whose posts then wait for its scripts. An
    /// answer older than the plugin's newest is stale: its verdict is dropped and its posts reach
    /// only running scripts. What comes back is delivered now.
    pub(super) fn answer(
        &mut self,
        plugin: &str,
        needed: Option<bool>,
        posts: Vec<PagePost>,
        at: u64,
    ) -> Vec<PagePost> {
        if needed.is_none() && posts.is_empty() {
            return posts;
        }
        if self.newest.get(plugin).is_some_and(|newest| at < *newest) {
            return posts;
        }
        self.newest.insert(plugin.to_owned(), at);
        let Some(bridge) = self
            .enabled
            .iter()
            .find(|bridge| bridge.plugin_id == plugin)
            .cloned()
        else {
            return posts;
        };
        let idle = self.idle.iter().any(|other| Arc::ptr_eq(other, &bridge));
        match needed {
            Some(false) => {
                if !idle {
                    self.idle.push(bridge);
                }
                self.refresh();
                Vec::new()
            }
            _ if idle && (needed == Some(true) || !posts.is_empty()) => {
                self.idle.retain(|other| !Arc::ptr_eq(other, &bridge));
                self.refresh();
                for (view, message) in posts {
                    self.hold(plugin, view, message);
                }
                Vec::new()
            }
            _ => posts,
        }
    }

    /// Holds `message` for `plugin`'s scripts in the sessions of `view` (every view for `None`);
    /// each keeps its newest [`MAX_POSTS`].
    pub(super) fn hold(&mut self, plugin: &str, view: Option<ViewId>, message: Value) {
        let sessions: Vec<String> = self
            .sessions
            .iter()
            .filter(|(_, attached)| view.is_none_or(|view| attached.view == view))
            .map(|(session, _)| session.clone())
            .collect();
        for session in sessions {
            let held = self
                .waiting
                .entry((session, plugin.to_owned()))
                .or_default();
            held.push(message.clone());
            if held.len() > MAX_POSTS {
                held.remove(0);
            }
        }
    }

    /// Every idle plugin runs again (the trust or the project changed, so what its component
    /// said may no longer hold); a verdict from before `at` is stale.
    pub(super) fn wake_all(&mut self, at: u64) {
        self.idle.clear();
        for bridge in &self.enabled {
            self.newest.insert(bridge.plugin_id.clone(), at);
        }
        self.refresh();
    }

    /// What `session` should change: its scripts whose bridge no longer runs, and the running
    /// bridges it has no script of; none for a session not known.
    pub(super) fn plan(&self, session: &str) -> Option<Plan> {
        let attached = self.sessions.get(session)?;
        let stale = attached
            .scripts
            .values()
            .filter(|injected| {
                !self
                    .plugins
                    .iter()
                    .any(|bridge| Arc::ptr_eq(bridge, &injected.bridge))
            })
            .cloned()
            .collect();
        let missing = self
            .plugins
            .iter()
            .filter(|bridge| {
                !attached
                    .scripts
                    .values()
                    .any(|injected| Arc::ptr_eq(&injected.bridge, bridge))
            })
            .cloned()
            .collect();
        Some(Plan {
            view: attached.view,
            stale,
            missing,
        })
    }

    /// The contexts of `plugin`'s world in `session`.
    pub(super) fn contexts_in(&self, session: &str, plugin: &str) -> Vec<i64> {
        self.contexts
            .iter()
            .filter(|((owner, _), id)| owner == session && id.as_str() == plugin)
            .map(|((_, context), _)| *context)
            .collect()
    }

    /// The posts waiting for `plugin`'s script in `session`, taken.
    pub(super) fn take_waiting(&mut self, session: &str, plugin: &str) -> Vec<Value> {
        self.waiting
            .remove(&(session.to_owned(), plugin.to_owned()))
            .unwrap_or_default()
    }

    fn refresh(&mut self) {
        self.plugins = self
            .enabled
            .iter()
            .filter(|bridge| !self.idle.iter().any(|idle| Arc::ptr_eq(idle, bridge)))
            .cloned()
            .collect();
        let running = &self.plugins;
        self.waiting
            .retain(|(_, owner), _| running.iter().any(|bridge| &bridge.plugin_id == owner));
    }
}

#[cfg(test)]
#[path = "pages_state_tests.rs"]
mod tests;
