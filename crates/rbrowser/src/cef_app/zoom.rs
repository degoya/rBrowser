//! The shell's pages never zoom (RB-080-50). Chromium keeps a page's zoom per host and across
//! restarts, so a level set once - by an earlier version, where Ctrl + wheel over the canvas
//! board zoomed the toolbar with it - would come back with every start. It is put back to none
//! when a page of the shell has loaded ([`reset`]). The pages take the wheel and the zoom keys
//! (`ui/src/zoomGuard.ts`, the panel runtime's guard) and their keyboard handler takes Ctrl with
//! Plus, Minus and 0 (`keys.rs`, [`crate::shell::is_zoom_key`]). All pages of the shell share
//! the host `rbrowser://ui`, so the shell view's load covers the status bar and the page windows
//! too; the canvas board and the page windows (`PagesClient`) reset on their own loads as well.
//!
//! A plugin panel is a frame of `rbrowser://plugin` in the panels window: one that does not run
//! the panel runtime (a third party's) zoomed the host on Ctrl + wheel, every window of the shell
//! with it, until a page loaded again (RB-099-34). Chromium zooms on Ctrl + wheel without a
//! callback to rBrowser (CEF 156 has none; `page_zoom.rs` reads the views' levels for the same
//! reason), so every page of the shell that loaded is held at none: its level is read a few
//! times a second and put back ([`hold_at_none`]). The shell grows with Windows' text size
//! through its pages' root font size instead ([`crate::text_scale`], RB-090-26): a CSS px stays
//! a DIP, so the native strips and the canvas board's frames keep matching the pages. UI thread.

use std::cell::{Cell, RefCell};

use cef::*;

use super::task::on_ui_after;
use super::views::core;

/// How often the levels of the shell's pages are read.
const POLL_MS: u32 = 250;

thread_local! {
    /// The pages of the shell whose zoom is held at none.
    static WATCHED: RefCell<Vec<Browser>> = const { RefCell::new(Vec::new()) };
    /// Whether the reading runs.
    static POLLING: Cell<bool> = const { Cell::new(false) };
}

/// A page whose zoom is held at none: a browser of the shell, or a test's stand-in.
pub(super) trait Zoomable {
    /// The page's identity; one entry per page.
    fn id(&self) -> i32;
    /// Whether the page is still open.
    fn alive(&self) -> bool;
    /// Chromium's zoom level; 0 is none.
    fn level(&self) -> f64;
    /// Sets the level.
    fn set_level(&self, level: f64);
}

impl Zoomable for Browser {
    fn id(&self) -> i32 {
        self.identifier()
    }

    fn alive(&self) -> bool {
        self.is_valid() != 0
    }

    fn level(&self) -> f64 {
        self.host().map_or(0.0, |host| host.zoom_level())
    }

    fn set_level(&self, level: f64) {
        if let Some(host) = self.host() {
            host.set_zoom_level(level);
        }
    }
}

/// Adds `page` to `watched`, once.
pub(super) fn watch<T: Zoomable>(watched: &mut Vec<T>, page: T) {
    if !watched.iter().any(|seen| seen.id() == page.id()) {
        watched.push(page);
    }
}

/// Lets the closed pages of `watched` go and puts every zoomed one back to none; how many were
/// zoomed. The pages share a host, so one put back can take the others with it: each is read
/// again before it is set.
pub(super) fn hold_at_none<T: Zoomable>(watched: &mut Vec<T>) -> usize {
    watched.retain(Zoomable::alive);
    let mut reset = 0;
    for page in watched.iter() {
        let level = page.level();
        if crate::shell::is_zoomed(level) {
            tracing::info!(level, "a page of the shell was zoomed: back to none");
            page.set_level(0.0);
            reset += 1;
        }
    }
    reset
}

/// Puts the zoom of `browser`, a page of the shell that just loaded, back to none, and holds it
/// there from now on.
pub fn reset(browser: Option<&mut Browser>) {
    let Some(browser) = browser else {
        return;
    };
    let mut page = vec![browser.clone()];
    hold_at_none(&mut page);
    WATCHED.with(|watched| watch(&mut *watched.borrow_mut(), browser.clone()));
    ensure_polling();
}

/// The shell view has loaded: its zoom is none, and what waited for the shell is shown.
pub fn shell_loaded(browser: Option<&mut Browser>) {
    reset(browser);
    if let Some(core) = core() {
        core.shell_ready();
    }
}

/// Starts reading the levels, once.
fn ensure_polling() {
    if POLLING.with(|polling| polling.replace(true)) {
        return;
    }
    on_ui_after(POLL_MS, tick);
}

/// One reading; then the next one, while a page of the shell is open.
fn tick() {
    let open = WATCHED.with(|watched| {
        let mut watched = watched.borrow_mut();
        hold_at_none(&mut *watched);
        !watched.is_empty()
    });
    if open {
        on_ui_after(POLL_MS, tick);
    } else {
        POLLING.with(|polling| polling.set(false));
    }
}

/// Lets every page go (the main window was destroyed, RB-080-91); the reading ends at its next
/// turn.
pub fn release() {
    WATCHED.with(|watched| watched.borrow_mut().clear());
}

wrap_load_handler! {
    // The page windows' loads (`PagesClient`): their zoom is put back and held at none.
    pub(super) struct PagesLoad {}

    impl LoadHandler {
        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: std::os::raw::c_int,
        ) {
            if frame.is_some_and(|frame| frame.is_main() != 0) {
                reset(browser);
            }
        }
    }
}

#[cfg(test)]
#[path = "zoom_tests.rs"]
mod tests;
