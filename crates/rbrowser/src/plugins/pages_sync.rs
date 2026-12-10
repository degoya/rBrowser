//! The browser side of [`PluginPages`]: each session brought to what the state says it should
//! hold ([`super::State::plan`]) - the scripts of plugins that no longer run taken out, those of
//! plugins that run injected. One change at a time, each read from the live state: a verdict or
//! a view that comes while scripts go in waits for them, then finds their identifiers (code
//! review of wave 100-w12, RB-090-37).

use std::sync::Arc;

use rb_engine::{EngineError, ViewId};
use rb_plugin_host::{PageBridge, receiver_call, stop_message};
use serde_json::json;

use super::PluginPages;
use super::state::Injected;
use crate::cdp::lock;

impl PluginPages {
    /// Brings every session to the state, after the changes before it.
    pub(super) async fn reconcile(&self) {
        let _turn = self.apply.lock().await;
        let sessions: Vec<String> = lock(&self.state).sessions.keys().cloned().collect();
        for session in sessions {
            self.reconcile_session(&session).await;
        }
    }

    /// Spawns [`PluginPages::reconcile`]: the state changed.
    pub(super) fn spawn_reconcile(&self) {
        if let Some(pages) = self.me.upgrade() {
            self.runtime.spawn(async move { pages.reconcile().await });
        }
    }

    async fn reconcile_session(&self, session: &str) {
        let Some(plan) = lock(&self.state).plan(session) else {
            return;
        };
        for injected in &plan.stale {
            self.take_out(session, injected).await;
        }
        if plan.missing.is_empty() {
            return;
        }
        if let Err(error) = self.enable(session).await {
            tracing::debug!(view = %plan.view, %error, "plugin page scripts not injected");
            return;
        }
        for bridge in &plan.missing {
            self.inject(session, plan.view, bridge).await;
        }
    }

    async fn enable(&self, session: &str) -> Result<(), EngineError> {
        self.cdp
            .call("Page.enable", json!({}), Some(session))
            .await?;
        self.cdp
            .call("Runtime.enable", json!({}), Some(session))
            .await?;
        Ok(())
    }

    async fn inject(&self, session: &str, view: ViewId, bridge: &Arc<PageBridge>) {
        let binding = json!({ "name": bridge.binding, "executionContextName": bridge.world });
        let script = json!({
            "source": bridge.source(view.0),
            "worldName": bridge.world,
            "runImmediately": true,
        });
        let result = async {
            self.cdp
                .call("Runtime.addBinding", binding, Some(session))
                .await?;
            self.cdp
                .call(
                    "Page.addScriptToEvaluateOnNewDocument",
                    script,
                    Some(session),
                )
                .await
        }
        .await;
        match result {
            Ok(answer) => {
                let identifier = answer["identifier"].as_str().unwrap_or_default().to_owned();
                // Recorded under the turn: the next change finds it, whatever it decided.
                if let Some(attached) = lock(&self.state).sessions.get_mut(session) {
                    attached.scripts.insert(
                        bridge.plugin_id.clone(),
                        Injected {
                            bridge: bridge.clone(),
                            identifier,
                        },
                    );
                }
            }
            Err(error) => tracing::debug!(
                %view,
                plugin_id = bridge.plugin_id.as_str(),
                %error,
                "a plugin's page script was not injected"
            ),
        }
    }

    /// Takes `injected` out of `session`: no longer in new documents, its binding gone, its
    /// running scripts stopped (`rbPlugin.onStop`).
    async fn take_out(&self, session: &str, injected: &Injected) {
        let bridge = &injected.bridge;
        let params = json!({ "identifier": injected.identifier });
        if let Err(error) = self
            .cdp
            .call(
                "Page.removeScriptToEvaluateOnNewDocument",
                params,
                Some(session),
            )
            .await
        {
            tracing::debug!(%error, "a plugin's page script was not removed");
        }
        let _ = self
            .cdp
            .call(
                "Runtime.removeBinding",
                json!({ "name": bridge.binding }),
                Some(session),
            )
            .await;
        // The contexts stay known: switched on again, the script runs in the same world of the
        // same document, and Chromium announces no new context for it (review finding F8). A
        // binding call meanwhile finds no running plugin and is ignored; a destroyed or cleared
        // context leaves with its event.
        let contexts = {
            let mut state = lock(&self.state);
            if let Some(attached) = state.sessions.get_mut(session)
                && attached
                    .scripts
                    .get(&bridge.plugin_id)
                    .is_some_and(|held| Arc::ptr_eq(&held.bridge, bridge))
            {
                attached.scripts.remove(&bridge.plugin_id);
            }
            state.contexts_in(session, &bridge.plugin_id)
        };
        let stop = receiver_call(&bridge.receiver, &stop_message());
        for context in contexts {
            self.evaluate(session, context, &stop).await;
        }
    }
}
