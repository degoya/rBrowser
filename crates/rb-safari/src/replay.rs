//! [`SafariReplay`]: the SyncHub's `rb_sync::Replay` for Safari views (RB-095-03). The flow of
//! one event is Firefox's (`rb_bidi::replay_flow`, RB-100-50); Safari gives it its transport
//! here: each event first sets the agent's replay marker, then clicks, hover and wheel resolve
//! their target through the agent and replay as WebDriver actions (`POST /actions`, CSS px of
//! the viewport); keys replay as keys with the held modifiers brought in step ([`HeldKeys`]);
//! scroll, input, change and focus are the agent's own commands - one resolver for every engine.
//! A target the agent does not find is [`ReplayOutcome::NotFound`]: the view is desynced as in
//! Chromium. With `block_submit` the view's submits stop for a moment. Iframe events are
//! skipped until frame offsets reach Safari. When another view leads, what the replay held is
//! released first. A Safari view is never a source: Safari locks a person's input in its
//! automated windows. iOS views (RB-095-04) replay a click as a touch and take no hover and no
//! wheel.
//!
//! The agent's steps stay one command each (marker, command, guard), not Firefox's one
//! evaluation (RB-100-32): `agent::command` boots the agent on demand in a new document, which
//! one script of its own would pass by.
//!
//! [`HeldKeys`]: rb_bidi::input::HeldKeys

use std::sync::{Arc, Mutex, Weak};

use async_trait::async_trait;
use rb_bidi::input::HeldKeys;
use rb_bidi::replay_flow::{
    Action, BLOCK_SUBMIT_MS, MARKER_MS, ReplayTransport, follow, replay_event,
};
use rb_engine::{EngineError, ViewId};
use rb_sync::{AgentCommand, CommandResult, Replay, ReplayOutcome, ReplayRequest};
use serde_json::Value;

use crate::agent::{self, BLOCK_SUBMIT};
use crate::engine::SafariEngine;
use crate::view::SafariView;

/// The replay of a Safari engine's views.
pub struct SafariReplay {
    engine: Weak<SafariEngine>,
}

impl SafariReplay {
    /// The replay into `engine`'s views.
    pub fn new(engine: &Arc<SafariEngine>) -> Self {
        Self {
            engine: Arc::downgrade(engine),
        }
    }
}

#[async_trait]
impl Replay for SafariReplay {
    async fn dispatch(&self, request: ReplayRequest) -> ReplayOutcome {
        let Some(view) = self
            .engine
            .upgrade()
            .and_then(|engine| engine.view(request.target))
        else {
            return ReplayOutcome::Unsupported;
        };
        if !request.top {
            return ReplayOutcome::Unsupported;
        }
        let Ok(_turn) = view.turn().await else {
            return ReplayOutcome::Unsupported;
        };
        follow(&*view, request.source).await;
        replay(&view, &request)
            .await
            .unwrap_or_else(|error| ReplayOutcome::Failed(error.to_string()))
    }
}

/// Replays `request` into `view`, within its turn.
pub async fn replay(
    view: &SafariView,
    request: &ReplayRequest,
) -> Result<ReplayOutcome, EngineError> {
    replay_event(view, request).await
}

/// A Safari view to the replay's flow: the agent's commands one by one, the input as
/// `POST /actions`.
#[async_trait]
impl ReplayTransport for SafariView {
    type Error = EngineError;

    /// The marker - a view whose agent did not answer still replays - then `command`; with
    /// `block` the submit guard after it, and after a resolve only when it found a point, right
    /// before the input.
    async fn agent(
        &self,
        block: bool,
        command: Option<&AgentCommand>,
    ) -> Result<CommandResult, EngineError> {
        let marker = AgentCommand::Replay { ms: MARKER_MS };
        if let Err(error) = agent::command(self.session(), &self.agent, &marker).await {
            tracing::debug!(%error, "replay marker not set");
        }
        let answer = match command {
            Some(command) => {
                self.checked(agent::command(self.session(), &self.agent, command).await)?
            }
            None => CommandResult::Done,
        };
        if block && (command.is_none() || matches!(answer, CommandResult::Ok { .. })) {
            let ms = Value::from(BLOCK_SUBMIT_MS);
            let blocked = self.session().execute(BLOCK_SUBMIT, vec![ms]).await;
            self.checked(blocked)?;
        }
        Ok(answer)
    }

    async fn perform(&self, action: Action<'_>) -> Result<(), EngineError> {
        let sources = match action {
            // On iOS a click is a touch; hover and the wheel have none (RB-095-04).
            Action::Input(input) => self.sources_for(input)?,
            Action::Keys(keyboard) => vec![keyboard],
        };
        if sources.is_empty() {
            return Ok(());
        }
        self.checked(self.session().perform_actions(sources).await)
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

    fn hover_and_wheel(&self) -> bool {
        !self.ios()
    }
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
