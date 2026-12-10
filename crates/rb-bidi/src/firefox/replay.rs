//! [`FirefoxReplay`]: the SyncHub's `rb_sync::Replay` for Firefox views (RB-040-02). The flow of
//! one event is [`crate::replay_flow`] (RB-100-50); Firefox gives it its transport here. Each event
//! starts with one evaluation in the agent ([`prologue`], RB-100-32): the replay marker (no
//! echo), the submit guard when asked, and the agent's command; clicks, hover and wheel, whose
//! command resolved their target, replay as real input (`input.performActions`, CSS px); keys
//! replay as keys ([`HeldKeys`]); scroll, input, change and focus are the agent's own commands.
//! Events from iframes are skipped (`Unsupported`) until the frame offsets of RB-020-03 reach
//! Firefox. When another view leads, every key and button still held is released first
//! (`input.releaseActions`). Every replay is counted by its kind and step ([`timing`]).
//!
//! [`HeldKeys`]: crate::input::HeldKeys

use std::sync::{Mutex, Weak};
use std::time::Instant;

use async_trait::async_trait;
use rb_engine::ViewId;
use rb_sync::{AgentCommand, CommandResult, Replay, ReplayOutcome, ReplayRequest};

use super::engine::FirefoxEngine;
use super::view::ViewState;
use super::{prologue, timing};
use crate::error::BidiError;
use crate::input::{HeldKeys, actions_for, perform_actions};
use crate::replay_flow::{
    Action, BLOCK_SUBMIT_MS, MARKER_MS, ReplayTransport, follow, replay_event,
};

/// The replay of a Firefox engine's views.
pub struct FirefoxReplay {
    engine: Weak<FirefoxEngine>,
}

impl FirefoxReplay {
    pub(crate) fn new(engine: Weak<FirefoxEngine>) -> Self {
        Self { engine }
    }
}

#[async_trait]
impl Replay for FirefoxReplay {
    async fn dispatch(&self, request: ReplayRequest) -> ReplayOutcome {
        let Some(view) = self
            .engine
            .upgrade()
            .and_then(|engine| engine.view_state(request.target))
        else {
            return ReplayOutcome::Unsupported;
        };
        if !request.top {
            return ReplayOutcome::Unsupported;
        }
        follow(&*view, request.source).await;
        replay(&view, &request)
            .await
            .unwrap_or_else(|error| ReplayOutcome::Failed(error.to_string()))
    }
}

/// Replays `request` into `view`, counted by its kind ([`timing`]).
pub async fn replay(view: &ViewState, request: &ReplayRequest) -> Result<ReplayOutcome, BidiError> {
    let started = Instant::now();
    let outcome = replay_event(view, request).await;
    if let (Ok(ReplayOutcome::Done), Some(counter)) = (&outcome, timing::counter_of(&request.event))
    {
        timing::record(counter, started);
    }
    outcome
}

/// A Firefox view to the replay's flow: the agent's step is the one prologue, the input one
/// `input.performActions`, each counted as its step.
#[async_trait]
impl ReplayTransport for ViewState {
    type Error = BidiError;

    /// The prologue in the view's agent ([`prologue`]): the echo marker, with `block` the submit
    /// guard, then `command` - one round trip, counted as [`timing::PROLOGUE`].
    async fn agent(
        &self,
        block: bool,
        command: Option<&AgentCommand>,
    ) -> Result<CommandResult, BidiError> {
        let started = Instant::now();
        let block_ms = block.then_some(BLOCK_SUBMIT_MS);
        let result = prologue::run(&self.client, &self.context, MARKER_MS, block_ms, command).await;
        timing::record(timing::PROLOGUE, started);
        match result {
            // The marker alone (a key without the guard): its failure - the context mid-navigation,
            // a discarded realm - costs the echo suppression, never the key.
            Err(error) if command.is_none() && !block => {
                tracing::debug!(%error, "the Firefox replay marker failed");
                Ok(CommandResult::Done)
            }
            result => result,
        }
    }

    /// One `input.performActions`, counted as [`timing::ACTIONS`].
    async fn perform(&self, action: Action<'_>) -> Result<(), BidiError> {
        let sources = match action {
            Action::Input(input) => actions_for(input).map_err(|reason| BidiError::Protocol {
                method: "input.performActions".to_owned(),
                reason,
            })?,
            Action::Keys(keyboard) => vec![keyboard],
        };
        let started = Instant::now();
        self.client
            .send(perform_actions(&self.context, sources))
            .await?;
        timing::record(timing::ACTIONS, started);
        Ok(())
    }

    async fn release(&self) {
        self.release_input().await;
    }

    fn held(&self) -> &Mutex<HeldKeys> {
        &self.held
    }

    fn leader(&self) -> &Mutex<Option<ViewId>> {
        &self.leader
    }
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
