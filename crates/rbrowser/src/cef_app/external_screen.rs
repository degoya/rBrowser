//! The screen the external windows are placed on (RB-100-63,
//! `crate::engines::window_memory::set_screen`): the main window's bounds and every display's
//! work area in DIP - the desktop's logical pixels, which Firefox (BiDi) and Safari (WebDriver)
//! place a window in. Measured when the window opens ([`start`]), on every move or resize of
//! the main window (`window.rs`) and every [`REFRESH_MS`] for a monitor added or removed; sent
//! on only when it changed. CEF's displays answer on Windows, macOS and Linux alike; without
//! one the placement keeps its default, beside the main window. A minimised main window is not
//! measured: its bounds are no place. UI thread.

use std::sync::Mutex;

use cef::*;
use rb_engine::external::{Screen, WindowRect};

use super::task::on_ui_after;
use super::views::UI;
use crate::cdp::lock;

/// How often the displays are measured again, for a monitor added or removed.
const REFRESH_MS: u32 = 5_000;

/// The screen sent last (no CEF object: nothing for `teardown.rs`).
static LAST: Mutex<Option<Screen>> = Mutex::new(None);

/// Measures the screen now and every [`REFRESH_MS`] while the main window lives.
pub fn start() {
    publish();
    refresh_later();
}

fn refresh_later() {
    on_ui_after(REFRESH_MS, || {
        if UI.with(|ui| ui.borrow().window.is_none()) {
            return;
        }
        publish();
        refresh_later();
    });
}

/// Measures the main window and the displays and hands them to the external windows when they
/// changed.
pub fn publish() {
    let Some(screen) = measure() else {
        return;
    };
    let changed = {
        let mut last = lock(&LAST);
        let changed = last.as_ref() != Some(&screen);
        if changed {
            *last = Some(screen.clone());
        }
        changed
    };
    if changed {
        tracing::debug!(?screen, "the external windows' screen");
        crate::engines::window_memory::set_screen(screen);
    }
}

/// The main window and every display's work area; `None` without a main window, while it is
/// minimised or has no size yet.
fn measure() -> Option<Screen> {
    let window = UI.with(|ui| ui.borrow().window.clone())?;
    if window.is_minimized() != 0 {
        return None;
    }
    let main = window_rect(&window.bounds_in_screen())?;
    let count = display_get_count();
    let mut displays: Vec<Option<Display>> = (0..count).map(|_| None).collect();
    if count > 0 {
        display_get_alls(Some(&mut displays));
    }
    let monitors = displays
        .iter()
        .flatten()
        .filter_map(|display| window_rect(&display.work_area()))
        .collect();
    Some(Screen { main, monitors })
}

/// A CEF rectangle as a window rectangle; `None` when it has no area.
fn window_rect(rect: &Rect) -> Option<WindowRect> {
    let width = u32::try_from(rect.width).ok().filter(|width| *width > 0)?;
    let height = u32::try_from(rect.height)
        .ok()
        .filter(|height| *height > 0)?;
    Some(WindowRect {
        x: rect.x,
        y: rect.y,
        width,
        height,
    })
}

#[cfg(test)]
#[path = "external_screen_tests.rs"]
mod tests;
