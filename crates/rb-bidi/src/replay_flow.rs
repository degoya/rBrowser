//! The replay of one sync event in a view driven over WebDriver - Firefox over BiDi
//! (`crate::firefox::replay`, RB-040-02) and Safari and iOS over classic WebDriver
//! (`rb_safari::replay`, RB-095-03, RB-095-04) - written once (RB-100-50). The engine hands in a
//! [`ReplayTransport`]: the step in the view's agent, the input, the release.
//!
//! Clicks, hover and wheel first resolve their target in the agent (behind the replay marker,
//! a click with `block_submit` also behind the submit guard) and replay as real input at its
//! point (CSS px of the viewport); keys replay as keys, with the modifiers the view holds
//! brought in step with the event's first ([`HeldKeys`]); scroll, input, change and focus are
//! the agent's own commands (`scroll`, `apply`, `focus`) - one resolver for every engine, role
//! and text selectors and the scroll anchor included. A target the agent does not find
//! desyncs the view, as in Chromium. When another view leads, what the replay held is released
//! first ([`follow`]).
//!
//! What stays with the engine: how the agent is reached (Firefox's one evaluation per event,
//! RB-100-32; Safari's commands one by one), the input sources (a touch on iOS), the counters,
//! and a view without hover and wheel ([`ReplayTransport::hover_and_wheel`]).

use std::sync::Mutex;

use async_trait::async_trait;
use rb_engine::{Button, InputEvent, Phase, ViewId};
use rb_sync::{
    AgentCommand, ChangeData, CommandResult, ElementTarget, MouseButton, ReplayOutcome,
    ReplayRequest, SyncEvent, is_file_skip,
};
use rb_util::lock;
use serde_json::Value;

use crate::input::HeldKeys;

/// How long the agent captures nothing around a replayed event.
pub const MARKER_MS: u32 = 500;
/// How long a follower's form submits are stopped after a replayed click or Enter.
pub const BLOCK_SUBMIT_MS: u32 = 1000;
/// CSS px per wheel line and per page (`WheelEvent.deltaMode` 1 and 2).
const LINE_PX: f64 = 40.0;
const PAGE_PX: f64 = 800.0;

/// Input for the view.
#[derive(Debug)]
pub enum Action<'a> {
    /// A pointer or wheel event at a resolved point; the engine makes its input sources.
    Input(&'a InputEvent),
    /// A keyboard source from [`HeldKeys::key`], ready to send.
    Keys(Value),
}

/// What an engine gives the replay of one of its views.
#[async_trait]
pub trait ReplayTransport: Send + Sync {
    /// The engine's error: the replay's error when a step fails.
    type Error: Send;

    /// The step in the view's agent: the replay marker (`MARKER_MS`), with `block` the submit
    /// guard (`BLOCK_SUBMIT_MS`), then `command`; its answer, `done` without a command. A
    /// marker that does not reach the agent never fails the step - a view without an agent
    /// still types.
    async fn agent(
        &self,
        block: bool,
        command: Option<&AgentCommand>,
    ) -> Result<CommandResult, Self::Error>;

    /// Replays `action` as real input in the view.
    async fn perform(&self, action: Action<'_>) -> Result<(), Self::Error>;

    /// Lets go of every key and button the replay holds in the view; failures are only logged.
    async fn release(&self);

    /// The modifier keys the view holds.
    fn held(&self) -> &Mutex<HeldKeys>;

    /// The view whose events the view replays last.
    fn leader(&self) -> &Mutex<Option<ViewId>>;

    /// Whether the view takes hover and the wheel (an iOS view does not).
    fn hover_and_wheel(&self) -> bool {
        true
    }
}

/// Makes `source` the leader of `transport`'s view; another leader than the last one starts from
/// nothing - what the replay held is released first.
pub async fn follow<T: ReplayTransport + ?Sized>(transport: &T, source: ViewId) {
    let new_leader = {
        let mut leader = lock(transport.leader());
        let changed = leader.is_some_and(|leader| leader != source);
        *leader = Some(source);
        changed
    };
    if new_leader {
        transport.release().await;
        *lock(transport.leader()) = Some(source);
    }
}

/// Replays the event of `request` (top frame) into `transport`'s view.
pub async fn replay_event<T: ReplayTransport + ?Sized>(
    transport: &T,
    request: &ReplayRequest,
) -> Result<ReplayOutcome, T::Error> {
    let block = request.block_submit;
    match &*request.event {
        // A click replays from `click`; the submit itself replays nowhere (leader only).
        SyncEvent::Pointer(_) | SyncEvent::Dblclick(_) | SyncEvent::Submit(_) => {
            Ok(ReplayOutcome::Unsupported)
        }
        SyncEvent::Click(mouse) | SyncEvent::Contextmenu(mouse) => {
            let button = if matches!(*request.event, SyncEvent::Contextmenu(_)) {
                Button::Right
            } else {
                match mouse.button {
                    MouseButton::Left => Button::Left,
                    MouseButton::Middle => Button::Middle,
                    MouseButton::Right => Button::Right,
                    MouseButton::None | MouseButton::Back | MouseButton::Forward => {
                        return Ok(ReplayOutcome::Unsupported);
                    }
                }
            };
            let (x, y) = match resolve(transport, &mouse.target, block).await? {
                Ok(point) => point,
                Err(outcome) => return Ok(outcome),
            };
            for phase in [Phase::Down, Phase::Up] {
                let input = InputEvent::Mouse {
                    phase,
                    x,
                    y,
                    button,
                    clicks: mouse.detail.max(1),
                    modifiers: mouse.modifiers,
                };
                transport.perform(Action::Input(&input)).await?;
            }
            // The click pressed and released its modifiers itself.
            lock(transport.held()).clicked(mouse.modifiers);
            Ok(ReplayOutcome::Done)
        }
        // A phone has no hover and no wheel; the scroll follows through `Scroll` (RB-095-04).
        SyncEvent::Hover(_) | SyncEvent::Wheel(_) if !transport.hover_and_wheel() => {
            Ok(ReplayOutcome::Unsupported)
        }
        SyncEvent::Hover(hover) => {
            let (x, y) = match resolve(transport, &hover.target, false).await? {
                Ok(point) => point,
                Err(outcome) => return Ok(outcome),
            };
            let input = InputEvent::Mouse {
                phase: Phase::Move,
                x,
                y,
                button: Button::None,
                clicks: 0,
                modifiers: 0,
            };
            transport.perform(Action::Input(&input)).await?;
            Ok(ReplayOutcome::Done)
        }
        SyncEvent::Wheel(wheel) => {
            let (x, y) = match resolve(transport, &wheel.target, false).await? {
                Ok(point) => point,
                Err(outcome) => return Ok(outcome),
            };
            let scale = match wheel.delta_mode {
                1 => LINE_PX,
                2 => PAGE_PX,
                _ => 1.0,
            };
            let input = InputEvent::Wheel {
                x,
                y,
                delta_x: wheel.delta_x * scale,
                delta_y: wheel.delta_y * scale,
            };
            transport.perform(Action::Input(&input)).await?;
            Ok(ReplayOutcome::Done)
        }
        SyncEvent::Scroll(scroll) => run(transport, &AgentCommand::Scroll(scroll.clone())).await,
        SyncEvent::Keydown(key) | SyncEvent::Keyup(key) => {
            let down = matches!(*request.event, SyncEvent::Keydown(_));
            let Some(keyboard) =
                lock(transport.held()).key(&key.key, &key.code, down, key.modifiers)
            else {
                return Ok(ReplayOutcome::Unsupported);
            };
            // The marker (and the guard) only: a view without an agent still types.
            transport.agent(block && down, None).await?;
            transport.perform(Action::Keys(keyboard)).await?;
            Ok(ReplayOutcome::Done)
        }
        SyncEvent::Input(input) => {
            // The replayed keys typed the text already; the agent sets the value only when it
            // still differs (an IME, autocorrect, a paste).
            let state = ChangeData {
                value: input.value.clone(),
                checked: None,
                selected: None,
                sensitive: input.sensitive,
                target: input.target.clone(),
            };
            run(transport, &AgentCommand::Apply(state)).await
        }
        // A file input carries no state: nothing to set, nothing desyncs.
        SyncEvent::Change(change) if is_file_skip(change) => Ok(ReplayOutcome::Done),
        SyncEvent::Change(change) => run(transport, &AgentCommand::Apply(change.clone())).await,
        SyncEvent::Focus(focus) => {
            let command = AgentCommand::Focus {
                target: focus.target.clone(),
            };
            run(transport, &command).await
        }
    }
}

/// The point of `target` in the view (behind the marker and, with `block`, the submit guard),
/// or the outcome when there is none.
async fn resolve<T: ReplayTransport + ?Sized>(
    transport: &T,
    target: &ElementTarget,
    block: bool,
) -> Result<Result<(f64, f64), ReplayOutcome>, T::Error> {
    let command = AgentCommand::Resolve {
        target: target.clone(),
    };
    Ok(match transport.agent(block, Some(&command)).await? {
        CommandResult::Ok { x, y, .. } => Ok((x, y)),
        CommandResult::Done => Err(ReplayOutcome::Failed(
            "the agent answered resolve without a point".to_owned(),
        )),
        other => Err(outcome_of(other)),
    })
}

/// Runs the agent's `command` in the view behind the marker; its answer is the outcome.
async fn run<T: ReplayTransport + ?Sized>(
    transport: &T,
    command: &AgentCommand,
) -> Result<ReplayOutcome, T::Error> {
    Ok(outcome_of(transport.agent(false, Some(command)).await?))
}

/// The replay outcome of an agent's answer. An error's message never quotes a value.
pub fn outcome_of(result: CommandResult) -> ReplayOutcome {
    match result {
        CommandResult::Ok { .. } | CommandResult::Done => ReplayOutcome::Done,
        CommandResult::NotFound => ReplayOutcome::NotFound,
        CommandResult::NotVisible => ReplayOutcome::NotVisible,
        CommandResult::Error { message } => ReplayOutcome::Failed(message),
    }
}

#[cfg(test)]
#[path = "replay_flow_tests.rs"]
mod tests;
