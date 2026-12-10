use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use rb_engine::{Button, InputEvent, Phase, ViewId};
use rb_sync::{AgentCommand, CommandResult, ReplayOutcome, ReplayRequest, SyncEvent};
use rb_util::lock;
use serde_json::{Value, json};

use super::*;
use crate::input::HeldKeys;

/// What the flow asked of the transport.
#[derive(Debug, PartialEq)]
enum Call {
    /// The agent's step: whether the submit guard was asked, the command's `cmd`.
    Agent(bool, Option<String>),
    Input(InputEvent),
    Keys(Value),
    Release,
}

/// A transport that records every call; the agent answers from a queue, a resolve at (10, 20)
/// and `done` when the queue is empty.
#[derive(Default)]
struct Fake {
    calls: Mutex<Vec<Call>>,
    answers: Mutex<VecDeque<CommandResult>>,
    held: Mutex<HeldKeys>,
    leader: Mutex<Option<ViewId>>,
    /// An iOS view: no hover, no wheel.
    phone: bool,
    /// `perform` fails.
    broken: bool,
}

impl Fake {
    fn answer(&self, result: CommandResult) {
        lock(&self.answers).push_back(result);
    }

    fn take(&self) -> Vec<Call> {
        std::mem::take(&mut *lock(&self.calls))
    }
}

#[async_trait]
impl ReplayTransport for Fake {
    type Error = String;

    async fn agent(
        &self,
        block: bool,
        command: Option<&AgentCommand>,
    ) -> Result<CommandResult, String> {
        let cmd = command.map(|command| {
            serde_json::to_value(command).expect("a command as JSON")["cmd"]
                .as_str()
                .expect("a cmd")
                .to_owned()
        });
        lock(&self.calls).push(Call::Agent(block, cmd));
        let queued = lock(&self.answers).pop_front();
        Ok(queued.unwrap_or(match command {
            Some(AgentCommand::Resolve { .. }) => CommandResult::Ok {
                x: 10.0,
                y: 20.0,
                scrolled: false,
            },
            _ => CommandResult::Done,
        }))
    }

    async fn perform(&self, action: Action<'_>) -> Result<(), String> {
        if self.broken {
            return Err("the view is gone".to_owned());
        }
        lock(&self.calls).push(match action {
            Action::Input(input) => Call::Input(input.clone()),
            Action::Keys(keys) => Call::Keys(keys),
        });
        Ok(())
    }

    async fn release(&self) {
        // As Firefox's: the leader goes with what was held.
        lock(&self.held).clear();
        *lock(&self.leader) = None;
        lock(&self.calls).push(Call::Release);
    }

    fn held(&self) -> &Mutex<HeldKeys> {
        &self.held
    }

    fn leader(&self) -> &Mutex<Option<ViewId>> {
        &self.leader
    }

    fn hover_and_wheel(&self) -> bool {
        !self.phone
    }
}

const TARGET: &str = r##"{"element":{"kind":"css","path":"#go"},"offset":{"x":0.5,"y":0.5}}"##;

fn target() -> Value {
    serde_json::from_str(TARGET).expect("target")
}

fn event(value: Value) -> SyncEvent {
    serde_json::from_value(value).expect("a sync event")
}

fn request(event: SyncEvent) -> ReplayRequest {
    ReplayRequest {
        source: ViewId(1),
        target: ViewId(7),
        top: true,
        frame: None,
        event: event.into(),
        block_submit: false,
    }
}

fn blocked(event: SyncEvent) -> ReplayRequest {
    let mut request = request(event);
    request.block_submit = true;
    request
}

fn click(button: &str, modifiers: u8) -> SyncEvent {
    event(
        json!({ "type": "click", "button": button, "detail": 1, "modifiers": modifiers,
                  "target": target() }),
    )
}

fn key(kind: &str, key: &str, code: &str, modifiers: u8) -> SyncEvent {
    event(
        json!({ "type": kind, "key": key, "code": code, "keyCode": 0, "location": 0,
                  "repeat": false, "modifiers": modifiers }),
    )
}

fn mouse(phase: Phase, button: Button, modifiers: u8) -> Call {
    Call::Input(InputEvent::Mouse {
        phase,
        x: 10.0,
        y: 20.0,
        button,
        clicks: 1,
        modifiers,
    })
}

fn resolve(block: bool) -> Call {
    Call::Agent(block, Some("resolve".to_owned()))
}

async fn replayed(fake: &Fake, request: ReplayRequest) -> ReplayOutcome {
    replay_event(fake, &request).await.expect("replayed")
}

#[tokio::test]
async fn a_click_resolves_its_target_then_presses_and_releases_there() {
    let fake = Fake::default();
    assert_eq!(
        replayed(&fake, request(click("left", 0))).await,
        ReplayOutcome::Done
    );
    assert_eq!(
        fake.take(),
        [
            resolve(false),
            mouse(Phase::Down, Button::Left, 0),
            mouse(Phase::Up, Button::Left, 0),
        ]
    );
}

#[tokio::test]
async fn a_follower_asks_the_submit_guard_with_the_click_s_resolve() {
    let fake = Fake::default();
    assert_eq!(
        replayed(&fake, blocked(click("left", 0))).await,
        ReplayOutcome::Done
    );
    assert_eq!(fake.take()[0], resolve(true));
}

#[tokio::test]
async fn a_context_menu_is_the_right_button_and_a_side_button_is_skipped() {
    let fake = Fake::default();
    let menu = event(
        json!({ "type": "contextmenu", "button": "left", "detail": 1,
                             "modifiers": 0, "target": target() }),
    );
    assert_eq!(replayed(&fake, request(menu)).await, ReplayOutcome::Done);
    assert_eq!(fake.take()[1], mouse(Phase::Down, Button::Right, 0));
    assert_eq!(
        replayed(&fake, request(click("back", 0))).await,
        ReplayOutcome::Unsupported
    );
    assert!(fake.take().is_empty(), "nothing reaches the view");
}

#[tokio::test]
async fn a_target_without_a_point_desyncs_without_input() {
    let fake = Fake::default();
    for (answer, outcome) in [
        (CommandResult::NotFound, ReplayOutcome::NotFound),
        (CommandResult::NotVisible, ReplayOutcome::NotVisible),
        (
            CommandResult::Done,
            ReplayOutcome::Failed("the agent answered resolve without a point".to_owned()),
        ),
        (
            CommandResult::Error {
                message: "refused".to_owned(),
            },
            ReplayOutcome::Failed("refused".to_owned()),
        ),
    ] {
        fake.answer(answer);
        assert_eq!(replayed(&fake, request(click("left", 0))).await, outcome);
        assert_eq!(fake.take(), [resolve(false)], "no input after {outcome:?}");
    }
}

#[tokio::test]
async fn hover_moves_the_pointer_and_the_wheel_scrolls_in_css_px() {
    let fake = Fake::default();
    let hover = event(json!({ "type": "hover", "target": target() }));
    assert_eq!(replayed(&fake, blocked(hover)).await, ReplayOutcome::Done);
    assert_eq!(
        fake.take(),
        [
            resolve(false),
            Call::Input(InputEvent::Mouse {
                phase: Phase::Move,
                x: 10.0,
                y: 20.0,
                button: Button::None,
                clicks: 0,
                modifiers: 0,
            }),
        ],
        "a hover never asks the guard"
    );
    // Pixels, lines of 40 px, pages of 800 px.
    for (mode, x, y, delta_x, delta_y) in [
        (0, 2, 3, 2.0, 3.0),
        (1, 0, 3, 0.0, 120.0),
        (2, 1, 0, 800.0, 0.0),
    ] {
        let wheel = event(
            json!({ "type": "wheel", "deltaX": x, "deltaY": y, "deltaMode": mode,
                                  "modifiers": 0, "target": target() }),
        );
        assert_eq!(replayed(&fake, request(wheel)).await, ReplayOutcome::Done);
        assert_eq!(
            fake.take(),
            [
                resolve(false),
                Call::Input(InputEvent::Wheel {
                    x: 10.0,
                    y: 20.0,
                    delta_x,
                    delta_y,
                }),
            ],
            "delta mode {mode}"
        );
    }
}

/// iOS (RB-095-04): a phone has no hover and no wheel; the scroll follows through `scroll`.
#[tokio::test]
async fn without_hover_and_wheel_neither_reaches_the_view() {
    let fake = Fake {
        phone: true,
        ..Fake::default()
    };
    let hover = event(json!({ "type": "hover", "target": target() }));
    assert_eq!(
        replayed(&fake, request(hover)).await,
        ReplayOutcome::Unsupported
    );
    let wheel = event(
        json!({ "type": "wheel", "deltaX": 0, "deltaY": 3, "deltaMode": 0,
                              "modifiers": 0, "target": target() }),
    );
    assert_eq!(
        replayed(&fake, request(wheel)).await,
        ReplayOutcome::Unsupported
    );
    assert!(fake.take().is_empty(), "not even the marker");
    assert_eq!(
        replayed(&fake, request(click("left", 0))).await,
        ReplayOutcome::Done,
        "a click still replays"
    );
}

#[tokio::test]
async fn keys_ask_the_marker_and_the_guard_only_on_the_way_down() {
    let fake = Fake::default();
    let down = key("keydown", "Enter", "Enter", 0);
    assert_eq!(replayed(&fake, blocked(down)).await, ReplayOutcome::Done);
    let up = key("keyup", "Enter", "Enter", 0);
    assert_eq!(replayed(&fake, blocked(up)).await, ReplayOutcome::Done);
    let keys = |kind: &str| {
        Call::Keys(json!({ "type": "key", "id": "keyboard",
                           "actions": [{ "type": kind, "value": "\u{E007}" }] }))
    };
    assert_eq!(
        fake.take(),
        [
            Call::Agent(true, None),
            keys("keyDown"),
            Call::Agent(false, None),
            keys("keyUp"),
        ]
    );
}

#[tokio::test]
async fn a_key_webdriver_cannot_type_is_skipped() {
    let fake = Fake::default();
    let dead = key("keydown", "Dead", "Quote", 0);
    assert_eq!(
        replayed(&fake, request(dead)).await,
        ReplayOutcome::Unsupported
    );
    assert!(fake.take().is_empty());
}

/// A click pressed and released its modifiers itself: the next key does not let them go again.
#[tokio::test]
async fn a_click_releases_the_modifiers_it_pressed() {
    let fake = Fake::default();
    let shift = 8; // MOD_SHIFT
    replayed(&fake, request(key("keydown", "Shift", "ShiftLeft", shift))).await;
    replayed(&fake, request(click("left", shift))).await;
    fake.take();
    replayed(&fake, request(key("keydown", "a", "KeyA", 0))).await;
    assert_eq!(
        fake.take()[1],
        Call::Keys(json!({ "type": "key", "id": "keyboard",
                           "actions": [{ "type": "keyDown", "value": "a" }] }))
    );
}

/// Scroll, form state and focus are the agent's own commands; its answer is the outcome.
#[tokio::test]
async fn scroll_form_state_and_focus_are_the_agent_s_commands() {
    let fake = Fake::default();
    let scroll = event(json!({ "type": "scroll", "x": 0, "y": 300, "maxX": 0, "maxY": 600 }));
    let input = event(
        json!({ "type": "input", "inputType": "insertText", "data": "a",
                              "value": "a", "target": target() }),
    );
    let change = event(json!({ "type": "change", "checked": true, "target": target() }));
    let focus = event(json!({ "type": "focus", "target": target() }));
    for event in [scroll, input, change, focus] {
        assert_eq!(replayed(&fake, blocked(event)).await, ReplayOutcome::Done);
    }
    let agent = |cmd: &str| Call::Agent(false, Some(cmd.to_owned()));
    assert_eq!(
        fake.take(),
        [
            agent("scroll"),
            agent("apply"),
            agent("apply"),
            agent("focus")
        ],
        "never the guard, never input"
    );
    fake.answer(CommandResult::NotFound);
    let focus = event(json!({ "type": "focus", "target": target() }));
    assert_eq!(
        replayed(&fake, request(focus)).await,
        ReplayOutcome::NotFound
    );
}

#[tokio::test]
async fn a_file_input_and_what_follows_from_a_click_send_nothing() {
    let fake = Fake::default();
    let file = event(json!({ "type": "change", "target": target() }));
    assert_eq!(replayed(&fake, request(file)).await, ReplayOutcome::Done);
    let pointer = event(
        json!({ "type": "pointer", "phase": "down", "button": "left",
                                "buttons": 1, "pointerType": "mouse", "modifiers": 0,
                                "target": target() }),
    );
    let submit = event(
        json!({ "type": "submit", "method": "post", "action": "http://x/",
                               "target": target() }),
    );
    for event in [pointer, submit] {
        assert_eq!(
            replayed(&fake, request(event)).await,
            ReplayOutcome::Unsupported
        );
    }
    assert!(fake.take().is_empty());
}

#[tokio::test]
async fn an_error_of_the_transport_is_the_replay_s_error() {
    let fake = Fake {
        broken: true,
        ..Fake::default()
    };
    let error = replay_event(&fake, &request(click("left", 0)))
        .await
        .expect_err("perform failed");
    assert_eq!(error, "the view is gone");
}

/// Another leader starts from nothing: what the last one held is released, once, and the new
/// one leads after it.
#[tokio::test]
async fn a_new_leader_releases_what_the_last_one_held() {
    let fake = Fake::default();
    follow(&fake, ViewId(1)).await;
    follow(&fake, ViewId(1)).await;
    assert!(fake.take().is_empty(), "the first and the same leader");
    follow(&fake, ViewId(2)).await;
    assert_eq!(fake.take(), [Call::Release]);
    assert_eq!(*lock(&fake.leader), Some(ViewId(2)));
    follow(&fake, ViewId(2)).await;
    assert!(fake.take().is_empty());
}

#[test]
fn every_answer_of_the_agent_has_its_outcome() {
    assert_eq!(outcome_of(CommandResult::Done), ReplayOutcome::Done);
    let point = CommandResult::Ok {
        x: 1.0,
        y: 2.0,
        scrolled: true,
    };
    assert_eq!(outcome_of(point), ReplayOutcome::Done);
    assert_eq!(outcome_of(CommandResult::NotFound), ReplayOutcome::NotFound);
    assert_eq!(
        outcome_of(CommandResult::NotVisible),
        ReplayOutcome::NotVisible
    );
    let refused = CommandResult::Error {
        message: "no".to_owned(),
    };
    assert_eq!(outcome_of(refused), ReplayOutcome::Failed("no".to_owned()));
}
