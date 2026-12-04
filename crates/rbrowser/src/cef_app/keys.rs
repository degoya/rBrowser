//! The keyboard handlers of every browser: each key-down goes to the leader state machine
//! first (`OnPreKeyEvent`, RB-010-17); what rBrowser takes never reaches the page, and Chromium
//! drops the character events that follow it. Each handler names the focus its browser stands
//! for ([`KeySource`]): the shell, the canvas board (the shell's keys and its own `Ctrl+0`,
//! RB-080-94), a grid view, or DevTools (the dock and the DevTools window, RB-010-06), where
//! `shortcuts.disableInDevtools` lets every key through. A key no browser
//! handled - the focus on the window, a panel or an overlay without a browser - reaches the main
//! window's delegate, which hands it on as the shell's (`window.rs`). In a grid view Ctrl+0,
//! Ctrl+Plus and Ctrl+Minus the leader does not take zoom the page (RB-090-20,
//! `page_zoom.rs`); on the board Ctrl+0 stays the canvas's 100 %.

use std::os::raw::c_int;
use std::time::Instant;

use cef::*;
use rb_engine::ViewId;

use super::views::{core, host};
use crate::control::KeyDown;
use crate::devtools::focus::KeySource;

/// The native event CEF hands `on_pre_key_event`: Windows' `MSG`.
#[cfg(windows)]
type OsEvent<'a> = Option<&'a mut sys::MSG>;
/// The native event CEF hands `on_pre_key_event`: an `NSEvent` pointer on macOS (RB-090-15).
#[cfg(target_os = "macos")]
type OsEvent<'a> = *mut u8;
/// The native event CEF hands `on_pre_key_event`: an X11 `XEvent` on Linux (RB-097-05).
#[cfg(target_os = "linux")]
type OsEvent<'a> = Option<&'a mut sys::XEvent>;

wrap_keyboard_handler! {
    // The keys of one view (`None`: the shell).
    pub struct ViewKeys {
        view: Option<ViewId>,
    }

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            os_event: OsEvent<'_>,
            _is_keyboard_shortcut: Option<&mut c_int>,
        ) -> c_int {
            let source = match self.view {
                None => KeySource::Shell,
                Some(_) => KeySource::View,
            };
            let in_flight = self.view.is_some_and(|view| {
                host().is_some_and(|host| host.key_in_flight(view))
            });
            let native = no_native_event(&os_event);
            let taken = if takes_shortcuts(self.view.is_some(), native, in_flight) {
                pre_key(source, event)
            } else {
                0
            };
            // What the leader left of Chromium's zoom keys zooms the page (RB-090-20).
            match (taken, self.view, event) {
                (0, Some(view), Some(event)) => super::page_zoom::on_key(view, event),
                _ => taken,
            }
        }
    }
}

wrap_keyboard_handler! {
    // The keys of the canvas board (RB-080-94): the shell's, and `Ctrl+0` for 100 %.
    pub struct BoardKeys {}

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: OsEvent<'_>,
            _is_keyboard_shortcut: Option<&mut c_int>,
        ) -> c_int {
            pre_key(KeySource::Board, event)
        }
    }
}

wrap_keyboard_handler! {
    // The keys of DevTools' own browsers: the docked frontend and the DevTools window.
    pub struct DevtoolsKeys {}

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: OsEvent<'_>,
            _is_keyboard_shortcut: Option<&mut c_int>,
        ) -> c_int {
            pre_key(KeySource::Devtools, event)
        }
    }
}

/// Whether a key may run rBrowser's shortcuts: always in the shell, in a grid view only when a
/// person typed it. A key a CDP client dispatched into a view (`Input.dispatchKeyEvent`: MCP's
/// `press_key`, the sync replay, a Playwright client) reaches the page only, so an agent cannot
/// run a command through its chord - the human-only ones included (RB-090-06, S13). A key counts
/// as dispatched while a key sent over CDP to the view is in flight (`in_flight`, every
/// platform, RB-100-18: the router marks it until the browser answered, and the browser answers
/// only after this handler ran), and on Windows also when CEF hands it without a native event.
pub(super) fn takes_shortcuts(view: bool, no_native_event: bool, in_flight: bool) -> bool {
    !(view && (no_native_event || in_flight))
}

/// Whether CEF handed the key without a native event: on Windows one dispatched over CDP, never
/// one typed. Not a sign elsewhere: on macOS Chromium builds an `NSEvent` for a dispatched key
/// with a native key code (`NativeInputEventBuilder`), and on Linux a typed key's `XEvent` is
/// not confirmed under Wayland/Ozone - there only the in-flight mark counts (RB-100-18).
#[cfg(windows)]
fn no_native_event(os_event: &OsEvent<'_>) -> bool {
    os_event.is_none()
}

#[cfg(not(windows))]
fn no_native_event(_os_event: &OsEvent<'_>) -> bool {
    false
}

/// Whether any key sent over CDP is in flight (RB-100-18): the main window's fallback for a key
/// no browser handled takes no shortcut meanwhile, since a dispatched key a page left unhandled
/// reaches it after the browser's own handler.
pub(super) fn dispatched_key_in_flight() -> bool {
    core().is_some_and(|core| !core.host().cdp().key_marks().is_idle())
}

/// Hands a key-down from `source` to the core; `1` when rBrowser takes it. Also the main
/// window's fallback for a focus outside every browser (`window.rs`, `on_key_event`).
pub(super) fn pre_key(source: KeySource, event: Option<&KeyEvent>) -> c_int {
    let (Some(event), Some(core)) = (event, core()) else {
        return 0;
    };
    let down = event.type_ == KeyEventType::RAWKEYDOWN || event.type_ == KeyEventType::KEYDOWN;
    // A page of the shell never zooms (RB-080-50): what the leader does not take of Chromium's
    // zoom keys ends here.
    let zoom = down
        && matches!(source, KeySource::Shell | KeySource::Board)
        && crate::shell::is_zoom_key(event.modifiers, event.windows_key_code);
    let Some(key) = KeyDown::from_event(
        down,
        event.modifiers,
        event.windows_key_code,
        event.character,
        event.unmodified_character,
    ) else {
        return c_int::from(zoom);
    };
    c_int::from(core.on_key_down(source.focus(), key, Instant::now()) || zoom)
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
