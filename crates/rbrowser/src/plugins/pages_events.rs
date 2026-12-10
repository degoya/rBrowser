//! The browser's events for [`PluginPages`]: the binding calls of the page scripts (requests,
//! events, logged lines, RB-060-12, RB-080-66) and the contexts of the plugins' worlds; the
//! posts that woke a plugin go to its script's first call (RB-090-37).

use std::sync::Arc;

use rb_engine::ViewId;
use rb_plugin_host::{
    PageBridge, PageInput, PageRefusal, parse_page_payload, post_message, receiver_call,
    reply_message,
};
use rb_plugin_types::codes;
use serde_json::Value;

use super::PluginPages;
use crate::cdp::{CdpEvent, lock};

impl PluginPages {
    /// Follows the browser's events for the page scripts: binding calls and the worlds' contexts.
    pub(super) fn watch(&self) {
        // A tap of their own: no burst of other events pushes a binding call out.
        let methods = [
            "Runtime.bindingCalled",
            "Runtime.executionContextCreated",
            "Runtime.executionContextDestroyed",
            "Runtime.executionContextsCleared",
            "Target.detachedFromTarget",
        ];
        let mut events = self.cdp.tap_methods(&methods, 4096);
        let weak = self.me.clone();
        self.runtime.spawn(async move {
            while let Some(event) = events.recv_shared().await {
                let missed = events.take_dropped();
                if missed > 0 {
                    tracing::warn!(missed, "CDP events dropped (plugin page scripts)");
                }
                let Some(pages) = weak.upgrade() else {
                    return;
                };
                pages.on_event(&event);
            }
        });
    }

    fn on_event(&self, event: &CdpEvent) {
        let params = &event.params;
        let Some(session) = event.session_id.as_deref() else {
            if event.method == "Target.detachedFromTarget"
                && let Some(session) = params["sessionId"].as_str()
            {
                lock(&self.state).drop_session(session);
            }
            return;
        };
        match event.method.as_str() {
            "Runtime.bindingCalled" => self.on_binding(session, params),
            "Runtime.executionContextCreated" => {
                let context = &params["context"];
                let (Some(id), Some(name)) = (context["id"].as_i64(), context["name"].as_str())
                else {
                    return;
                };
                let mut state = lock(&self.state);
                let owner = state
                    .plugins
                    .iter()
                    .find(|bridge| bridge.world == name)
                    .map(|bridge| bridge.plugin_id.clone());
                if let Some(owner) = owner {
                    state.contexts.insert((session.to_owned(), id), owner);
                }
            }
            "Runtime.executionContextDestroyed" => {
                if let Some(id) = params["executionContextId"].as_i64() {
                    lock(&self.state).contexts.remove(&(session.to_owned(), id));
                }
            }
            "Runtime.executionContextsCleared" => lock(&self.state)
                .contexts
                .retain(|(owner, _), _| owner != session),
            _ => {}
        }
    }

    fn on_binding(&self, session: &str, params: &Value) {
        let Some(name) = params["name"].as_str() else {
            return;
        };
        let Some(context) = params["executionContextId"].as_i64() else {
            return;
        };
        let (view, bridge, held) = {
            let mut state = lock(&self.state);
            let Some(bridge) = state.plugins.iter().find(|bridge| bridge.binding == name) else {
                return;
            };
            let Some(view) = state.sessions.get(session).map(|attached| attached.view) else {
                return;
            };
            // Only the plugin's own world holds its binding; anything else is refused.
            if state.contexts.get(&(session.to_owned(), context)) != Some(&bridge.plugin_id) {
                tracing::debug!(%view, "a plugin binding call from outside its world");
                return;
            }
            let bridge = bridge.clone();
            let held = state.take_waiting(session, &bridge.plugin_id);
            (view, bridge, held)
        };
        self.flush(session, context, &bridge, held);
        let payload = params["payload"].as_str().unwrap_or_default();
        let reply_id = match parse_page_payload(payload) {
            Ok(PageInput::Emit { message }) => {
                if let Some(inbox) = self.inbox.upgrade() {
                    inbox.emit(&bridge.plugin_id, view, message);
                }
                return;
            }
            Ok(PageInput::Request { id, message }) => {
                self.spawn_request(session, context, view, bridge, id, message);
                return;
            }
            Ok(PageInput::Log(line)) => {
                if let Some(inbox) = self.inbox.upgrade() {
                    inbox.log(&bridge.plugin_id, view, line);
                }
                return;
            }
            Err(PageRefusal::TooLarge { id }) => id.map(|id| (id, codes::TOO_LARGE)),
            Err(PageRefusal::Malformed { id }) => id.map(|id| (id, codes::INVALID)),
        };
        tracing::debug!(%view, plugin_id = bridge.plugin_id.as_str(), "a page message refused");
        if let (Some((id, code)), Some(pages)) = (reply_id, self.me.upgrade()) {
            let session = session.to_owned();
            self.runtime.spawn(async move {
                let reply = reply_message(id, Err(code));
                let expression = receiver_call(&bridge.receiver, &reply);
                pages.evaluate(&session, context, &expression).await;
            });
        }
    }

    /// RB-090-37: the posts that woke the plugin, to its script that now calls the host.
    fn flush(&self, session: &str, context: i64, bridge: &PageBridge, held: Vec<Value>) {
        let Some(pages) = self.me.upgrade().filter(|_| !held.is_empty()) else {
            return;
        };
        let (session, receiver) = (session.to_owned(), bridge.receiver.clone());
        self.runtime.spawn(async move {
            for message in held {
                let expression = receiver_call(&receiver, &post_message(&message));
                pages.evaluate(&session, context, &expression).await;
            }
        });
    }

    fn spawn_request(
        &self,
        session: &str,
        context: i64,
        view: ViewId,
        bridge: Arc<PageBridge>,
        id: u32,
        message: Value,
    ) {
        let (Some(pages), Some(inbox)) = (self.me.upgrade(), self.inbox.upgrade()) else {
            return;
        };
        let session = session.to_owned();
        self.runtime.spawn(async move {
            let answer = inbox.request(&bridge.plugin_id, view, message).await;
            let reply = reply_message(id, answer.as_ref().map_err(String::as_str));
            let expression = receiver_call(&bridge.receiver, &reply);
            pages.evaluate(&session, context, &expression).await;
        });
    }
}
