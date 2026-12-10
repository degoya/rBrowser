//! The timing counters of the Firefox replay (RB-100-32), in the app's registry
//! (`rb_util::perf`, the MCP tool `app_perf`): one per event kind for the whole replay of one
//! event in the view (`firefox.replay.<kind>`), and one per step of it - the prologue in the
//! agent ([`PROLOGUE`]) and `input.performActions` ([`ACTIONS`]).
//!
//! `sync.replay.firefox` runs from the hub's routing, so it holds the wait in the view's queue
//! as well: a p95 there far above every kind's here is a queue that grew, not one slow event.
//! The view replays its queue one event after the other, so when the events come faster than
//! one replay takes, every later one waits longer (K11 leads a wheel every 100 ms).

use std::time::Instant;

use rb_sync::SyncEvent;

/// A click or context menu: the prologue, then press and release.
pub const CLICK: &str = "firefox.replay.click";
/// A hover: the prologue, then a pointer move.
pub const HOVER: &str = "firefox.replay.hover";
/// A wheel: the prologue, then a wheel action.
pub const WHEEL: &str = "firefox.replay.wheel";
/// A key down or up: the prologue, then the keyboard actions.
pub const KEY: &str = "firefox.replay.key";
/// A scroll: the prologue with the agent's `scroll`.
pub const SCROLL: &str = "firefox.replay.scroll";
/// An input, a change: the prologue with the agent's `apply`.
pub const FORM: &str = "firefox.replay.form";
/// A focus: the prologue with the agent's `focus`.
pub const FOCUS: &str = "firefox.replay.focus";
/// The step in the agent: the echo marker, the submit guard, the agent's command - one
/// `script.evaluate`.
pub const PROLOGUE: &str = "firefox.replay.step.prologue";
/// The step in Firefox's input: one `input.performActions`.
pub const ACTIONS: &str = "firefox.replay.step.actions";

/// Every counter of the Firefox replay.
pub const ALL: [&str; 9] = [
    CLICK, HOVER, WHEEL, KEY, SCROLL, FORM, FOCUS, PROLOGUE, ACTIONS,
];

/// The counter of a replay of `event`; `None` for what Firefox does not replay.
pub fn counter_of(event: &SyncEvent) -> Option<&'static str> {
    match event {
        SyncEvent::Click(_) | SyncEvent::Contextmenu(_) => Some(CLICK),
        SyncEvent::Hover(_) => Some(HOVER),
        SyncEvent::Wheel(_) => Some(WHEEL),
        SyncEvent::Keydown(_) | SyncEvent::Keyup(_) => Some(KEY),
        SyncEvent::Scroll(_) => Some(SCROLL),
        SyncEvent::Input(_) | SyncEvent::Change(_) => Some(FORM),
        SyncEvent::Focus(_) => Some(FOCUS),
        SyncEvent::Pointer(_) | SyncEvent::Dblclick(_) | SyncEvent::Submit(_) => None,
    }
}

/// Records the time since `started` under `counter`.
pub fn record(counter: &'static str, started: Instant) {
    rb_util::perf::record(counter, started.elapsed());
}

#[cfg(test)]
#[path = "timing_tests.rs"]
mod tests;
