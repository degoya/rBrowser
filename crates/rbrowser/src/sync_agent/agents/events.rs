//! The CDP events the agents follow: the contexts of their world, the iframes' sessions and
//! the agents' binding calls, which become [`AgentReport`]s. A child of `agents`: it shares
//! [`SyncAgents`]' state.

use rb_sync::{AgentMessage, BINDING_NAME, WORLD_NAME};
use serde_json::Value;

use super::{AgentReport, Session, SyncAgents};
use crate::cdp::{CdpEvent, lock};

/// The events the agents follow, on a tap of their own: no burst of others (screencast frames,
/// network) pushes a binding call or a context out.
const EVENTS: &[&str] = &[
    "Runtime.bindingCalled",
    "Runtime.executionContextCreated",
    "Runtime.executionContextDestroyed",
    "Runtime.executionContextsCleared",
    "Target.attachedToTarget",
    "Target.detachedFromTarget",
];
/// Events of [`EVENTS`] kept while the agents are busy.
const TAP_CAPACITY: usize = 4096;

impl SyncAgents {
    pub(super) fn watch(&self) {
        let mut events = self.cdp.tap_methods(EVENTS, TAP_CAPACITY);
        let weak = self.me.clone();
        self.runtime.spawn(async move {
            while let Some(event) = events.recv_shared().await {
                let missed = events.take_dropped();
                if missed > 0 {
                    tracing::warn!(missed, "CDP events dropped (sync agents)");
                }
                let Some(agents) = weak.upgrade() else {
                    return;
                };
                agents.on_event(&event);
            }
        });
    }

    fn on_event(&self, event: &CdpEvent) {
        let Some(session) = event.session_id.as_deref() else {
            if event.method == "Target.detachedFromTarget" {
                self.on_detached(&event.params);
            }
            return;
        };
        let params = &event.params;
        match event.method.as_str() {
            "Runtime.bindingCalled" => self.on_binding(session, params),
            "Runtime.executionContextCreated" => {
                let context = &params["context"];
                let (Some(id), Some(frame)) = (
                    context["id"].as_i64(),
                    context.pointer("/auxData/frameId").and_then(Value::as_str),
                ) else {
                    return;
                };
                // Kept even before the session is known: an iframe's `runImmediately` world
                // can be reported before its `Target.attachedToTarget` is handled. Only the
                // agent's world is kept, and a detach prunes it.
                if context["name"] == WORLD_NAME {
                    lock(&self.state).contexts.insert(session, frame, id);
                }
            }
            "Runtime.executionContextDestroyed" => {
                if let Some(id) = params["executionContextId"].as_i64() {
                    lock(&self.state).contexts.remove(session, id);
                }
            }
            "Runtime.executionContextsCleared" => lock(&self.state).contexts.clear(session),
            "Target.attachedToTarget" => self.on_attached(session, params),
            "Target.detachedFromTarget" => self.on_detached(params),
            _ => {}
        }
    }

    /// An iframe of a known session was attached: it gets the view's agent too.
    fn on_attached(&self, parent: &str, params: &Value) {
        if params.pointer("/targetInfo/type").and_then(Value::as_str) != Some("iframe") {
            return;
        }
        let Some(child) = params["sessionId"].as_str() else {
            return;
        };
        let config = {
            let mut state = lock(&self.state);
            let Some(view) = state.sessions.get(parent).map(|entry| entry.view) else {
                return;
            };
            state.sessions.insert(
                child.to_owned(),
                Session {
                    view,
                    top_frame: None,
                },
            );
            state.configs.get(&view).copied()
        };
        let (Some(config), Some(agents)) = (config, self.me.upgrade()) else {
            return;
        };
        let child = child.to_owned();
        self.runtime.spawn(async move {
            if let Err(error) = agents.inject_into(&child, config).await {
                tracing::debug!(%error, "sync agent not injected into an iframe");
            }
        });
    }

    fn on_detached(&self, params: &Value) {
        if let Some(session) = params["sessionId"].as_str() {
            let mut state = lock(&self.state);
            state.sessions.remove(session);
            state.contexts.clear(session);
        }
    }

    fn on_binding(&self, session: &str, params: &Value) {
        if params["name"] != BINDING_NAME {
            return;
        }
        let context = params["executionContextId"].as_i64();
        let (view, frame_id) = {
            let state = lock(&self.state);
            let Some(view) = state.sessions.get(session).map(|entry| entry.view) else {
                return;
            };
            let frame = context
                .and_then(|id| state.contexts.frame_of(session, id))
                .map(str::to_owned);
            (view, frame)
        };
        let payload = params["payload"].as_str().unwrap_or_default();
        let message = match rb_sync::parse_message(payload) {
            Ok(message) => message,
            Err(error) => {
                tracing::debug!(%view, %error, "sync agent message refused");
                return;
            }
        };
        // A new document's agent booted with the configuration of the inject; it gets the
        // current one (the active view may have changed since) - read when it is sent, so a
        // configure meanwhile is not overwritten by an older one.
        if let (AgentMessage::Ready(_), Some(context), Some(agents)) =
            (&message, context, self.me.upgrade())
        {
            let session = session.to_owned();
            self.runtime.spawn(async move {
                agents.configure_ready(view, &session, context).await;
                // Then the page's direction, language and pseudo-localisation (RB-092-02).
                agents.locale_ready(view, &session, context).await;
            });
        }
        // No subscriber is not an error.
        let _ = self.reports.send(AgentReport {
            view,
            frame_id,
            message,
        });
    }
}
