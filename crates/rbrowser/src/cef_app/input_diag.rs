//! The input diagnosis of the macOS main window (RB-100-20): on the tester's Mac the menu bar and
//! the views' pages take input, the main window's own web content (toolbar, board, status bar)
//! none - no hover, no click, a beep for every key. Which window and which view AppKit gives a
//! click to, which window is key, and what lies over the shell are written to the normal log,
//! so one diagnostics ZIP names the cause.
//!
//! The AppKit half (`macos/input_diag.rs`, [`appkit`]) gathers the facts: per mouse-down and
//! key-down in `RbApplication::sendEvent:` (`macos/application.rs`), per key-window change, per
//! overlay built ([`overlay_built`]) and in a dump of every window and its view tree after the
//! main window is shown and after a layout rebuild ([`schedule_dump`]). This half holds what
//! runs on every platform and is tested there: the budgets that keep the log small, the tree
//! walk and the lines. Elsewhere [`schedule_dump`] and [`overlay_built`] do nothing.
//!
//! The lines go to the target [`TARGET`] at `info`, the default level of the log (`rb_diag`):
//! the tester runs default settings, and the budgets hold a start to a few hundred lines. No
//! line holds what was typed (a key-down names no key), a URL or a page's content: a window's
//! title is logged only when the app set it ([`set_own_title`]; a popup or the native DevTools
//! window carries a page's title or address and shows as [`FOREIGN_TITLE`]), cut to
//! [`MAX_TITLE`] characters.

#![cfg_attr(
    not(target_os = "macos"),
    allow(
        dead_code,
        reason = "the AppKit half (macOS) is the only caller; the tests run everywhere"
    )
)]

use std::collections::VecDeque;
use std::fmt;
use std::sync::Mutex;

use cef::{CefString, ImplWindow, Window};

use rb_engine::{CellRect, ViewId};

#[cfg(target_os = "macos")]
#[path = "macos/input_diag.rs"]
pub(super) mod appkit;

/// The log target of every line.
pub const TARGET: &str = "rbrowser::mac_input";
/// Mouse-downs and key-downs logged per start.
pub const EVENT_LIMIT: u32 = 30;
/// Key-window changes logged per start.
pub const KEY_CHANGE_LIMIT: u32 = 40;
/// Overlays logged per start (eight views, four layouts).
pub const OVERLAY_LIMIT: u32 = 32;
/// Window dumps per start: the first after the main window is shown, then layout rebuilds.
pub const DUMP_LIMIT: u32 = 4;
/// How long a dump waits after its cause, so the browsers' views exist.
pub const DUMP_DELAY_MS: u32 = 1500;
/// Windows listed per dump.
pub const MAX_WINDOWS: usize = 32;
/// View lines per dump, every window's tree together.
pub const MAX_DUMP_VIEWS: usize = 160;
/// Levels of a view tree below its window's content view.
pub const MAX_VIEW_DEPTH: usize = 12;
/// Views of a hit-test chain, from the view hit up to the content view.
pub const MAX_HIT_CHAIN: usize = 16;
/// Characters of a window title or class name.
pub const MAX_TITLE: usize = 60;
/// What a window whose title the app did not set shows in place of it.
pub const FOREIGN_TITLE: &str = "<foreign>";
/// The titles of the app's own windows kept for [`OwnTitles::shown`].
pub const MAX_OWN_TITLES: usize = 32;

// A start writes at most about a thousand lines of the diagnosis.
const _: () = assert!(
    EVENT_LIMIT as usize
        + KEY_CHANGE_LIMIT as usize
        + OVERLAY_LIMIT as usize
        + DUMP_LIMIT as usize * (1 + MAX_WINDOWS + MAX_DUMP_VIEWS)
        <= 1000
);

/// How many of one kind of line a start writes: the first `limit` in full, then one line that
/// says the rest are only counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    limit: u32,
    seen: u32,
}

/// What [`Budget::next`] allows for one more occurrence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// Log it in full; the 1-based count.
    Log(u32),
    /// The first past the limit: say that the rest are only counted.
    Exhausted,
    /// Count it only.
    Quiet,
}

impl Budget {
    /// A budget of `limit` full lines.
    pub const fn new(limit: u32) -> Self {
        Self { limit, seen: 0 }
    }

    /// Counts one more occurrence and says what to log.
    pub fn next(&mut self) -> Turn {
        self.seen = self.seen.saturating_add(1);
        if self.seen <= self.limit {
            Turn::Log(self.seen)
        } else if self.seen == self.limit.saturating_add(1) {
            Turn::Exhausted
        } else {
            Turn::Quiet
        }
    }

    /// Every occurrence so far, logged or not.
    pub const fn seen(&self) -> u32 {
        self.seen
    }
}

/// A rectangle as AppKit (points, origin bottom left of the screen or window) or CEF (DIP,
/// origin top left) gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl fmt::Display for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "({:.0},{:.0} {:.0}x{:.0})",
            self.x, self.y, self.width, self.height
        )
    }
}

impl From<&cef::Rect> for Frame {
    fn from(rect: &cef::Rect) -> Self {
        Self {
            x: f64::from(rect.x),
            y: f64::from(rect.y),
            width: f64::from(rect.width),
            height: f64::from(rect.height),
        }
    }
}

impl From<CellRect> for Frame {
    fn from(rect: CellRect) -> Self {
        Self {
            x: f64::from(rect.x),
            y: f64::from(rect.y),
            width: f64::from(rect.width),
            height: f64::from(rect.height),
        }
    }
}

/// One window of the app, as a dump, a key change and an event's target show it.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowFacts {
    /// `windowNumber`, the window's name in every other line.
    pub number: isize,
    pub class: String,
    pub title: String,
    pub frame: Frame,
    pub level: isize,
    /// `orderedIndex`: 0 is the front-most of the app's windows.
    pub order: isize,
    pub visible: bool,
    pub key: bool,
    pub main: bool,
    pub can_key: bool,
    pub ignores_mouse: bool,
    pub alpha: f64,
    /// The parent window's number: a child window (an overlay host) has one.
    pub parent: Option<isize>,
    pub children: Vec<isize>,
}

impl fmt::Display for WindowFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "#{} {} \"{}\" frame={} level={} order={} visible={} key={} main={} can_key={} \
             ignores_mouse={} alpha={:.2} parent={} children=[",
            self.number,
            self.class,
            self.title,
            self.frame,
            self.level,
            self.order,
            flag(self.visible),
            flag(self.key),
            flag(self.main),
            flag(self.can_key),
            flag(self.ignores_mouse),
            self.alpha,
            number(self.parent, "-"),
        )?;
        for (index, child) in self.children.iter().enumerate() {
            let comma = if index == 0 { "" } else { "," };
            write!(f, "{comma}#{child}")?;
        }
        f.write_str("]")
    }
}

/// One view of a window's tree.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewFacts {
    pub class: String,
    /// Its bounds in its window's coordinates.
    pub frame: Frame,
    pub hidden: bool,
    pub alpha: f64,
    /// The opacity of its layer, when it has one.
    pub layer_opacity: Option<f32>,
    pub subviews: usize,
}

/// A view on the way from the view a click hit up to the window's content view.
#[derive(Clone, Debug, PartialEq)]
pub struct HitStep {
    pub class: String,
    pub frame: Frame,
}

/// The kinds of event the diagnosis logs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    LeftMouse,
    RightMouse,
    OtherMouse,
    Key,
}

impl fmt::Display for EventKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::LeftMouse => "left-down",
            Self::RightMouse => "right-down",
            Self::OtherMouse => "other-down",
            Self::Key => "key-down",
        })
    }
}

/// One mouse-down or key-down as `sendEvent:` sees it: before it is dispatched, and the first
/// responder of its window after.
#[derive(Clone, Debug, PartialEq)]
pub struct EventFacts {
    pub index: u32,
    pub kind: EventKind,
    /// `locationInWindow`.
    pub location: (f64, f64),
    /// The event's `windowNumber`: set even when the window is not one of the app's.
    pub window_number: isize,
    /// The event's window.
    pub target: Option<WindowFacts>,
    pub key_window: Option<isize>,
    pub main_window: Option<isize>,
    pub app_active: bool,
    /// The target's `contentView hitTest:` result first, then its superviews.
    pub hit: Vec<HitStep>,
    pub responder_before: Option<String>,
    pub responder_after: Option<String>,
}

/// The line of one event.
pub fn event_line(event: &EventFacts) -> String {
    let window = match &event.target {
        Some(target) => format!("#{}", target.number),
        None => format!("none({})", event.window_number),
    };
    let target = event
        .target
        .as_ref()
        .map_or_else(|| "-".to_owned(), ToString::to_string);
    let hit = if event.hit.is_empty() {
        "-".to_owned()
    } else {
        event
            .hit
            .iter()
            .map(|step| format!("{} {}", step.class, step.frame))
            .collect::<Vec<_>>()
            .join(" < ")
    };
    format!(
        "input #{} {} at ({:.0},{:.0}) window={window} key={} main={} active={}; target: {target}; \
         hit: {hit}; responder: {} -> {}",
        event.index,
        event.kind,
        event.location.0,
        event.location.1,
        number(event.key_window, "none"),
        number(event.main_window, "none"),
        flag(event.app_active),
        event.responder_before.as_deref().unwrap_or("-"),
        event.responder_after.as_deref().unwrap_or("-"),
    )
}

/// The line of a view `depth` levels below its window's content view.
pub fn view_line(depth: usize, view: &ViewFacts) -> String {
    let layer = view
        .layer_opacity
        .map_or_else(|| "-".to_owned(), |opacity| format!("{opacity:.2}"));
    format!(
        "{}{} frame={} hidden={} alpha={:.2} layer={layer} subviews={}",
        "  ".repeat(depth),
        view.class,
        view.frame,
        flag(view.hidden),
        view.alpha,
        view.subviews,
    )
}

/// The line of a key-window change.
pub fn key_change_line(became: bool, window: &WindowFacts) -> String {
    let what = if became { "became key" } else { "resigned key" };
    format!("{what} (child={}): {window}", flag(window.parent.is_some()))
}

/// The line of an overlay just built: the rectangle the core computed beside CEF's own, in the
/// window and on the screen (DIP).
pub fn overlay_line(
    view: &str,
    expected: Option<Frame>,
    bounds: Frame,
    in_screen: Frame,
    visible: bool,
    drawn: bool,
) -> String {
    let expected = expected.map_or_else(|| "hidden".to_owned(), |frame| frame.to_string());
    format!(
        "overlay of view {view}: expected={expected} bounds={bounds} in_screen={in_screen} \
         visible={} drawn={}",
        flag(visible),
        flag(drawn),
    )
}

/// The first line of dump `index`.
pub fn dump_header(reason: &str, index: u32, windows: usize, events_seen: u32) -> String {
    let mut line = format!(
        "window dump {index}/{DUMP_LIMIT} ({reason}): {windows} windows, {events_seen} input \
         events so far"
    );
    if windows > MAX_WINDOWS {
        line.push_str(&format!(", the first {MAX_WINDOWS} listed"));
    }
    line
}

/// The line after the last of `limit` lines of one kind.
pub fn exhausted_line(what: &str, limit: u32) -> String {
    format!("the first {limit} {what} are logged; later ones are only counted")
}

/// The titles the app gave its own windows, the newest [`MAX_OWN_TITLES`].
#[derive(Debug, Default)]
pub struct OwnTitles {
    titles: VecDeque<String>,
}

impl OwnTitles {
    /// Keeps `title`, one of the app's own; the oldest goes when [`MAX_OWN_TITLES`] are kept.
    pub fn add(&mut self, title: &str) {
        if self.titles.iter().any(|kept| kept == title) {
            return;
        }
        if self.titles.len() == MAX_OWN_TITLES {
            self.titles.pop_front();
        }
        self.titles.push_back(title.to_owned());
    }

    /// `title` as a line shows it: on one line when the app set it (or it is empty), else
    /// [`FOREIGN_TITLE`].
    #[must_use]
    pub fn shown(&self, title: &str) -> String {
        if title.is_empty() || self.titles.iter().any(|kept| kept == title) {
            one_line(title)
        } else {
            FOREIGN_TITLE.to_owned()
        }
    }
}

static OWN_TITLES: Mutex<OwnTitles> = Mutex::new(OwnTitles {
    titles: VecDeque::new(),
});

/// Titles `window`, one of the app's own: the diagnosis logs only titles set here. UI thread.
pub fn set_own_title(window: &Window, title: &str) {
    rb_util::lock(&OWN_TITLES).add(title);
    window.set_title(Some(&CefString::from(title)));
}

/// A window's `title` as the lines show it ([`OwnTitles::shown`]).
pub fn shown_title(title: &str) -> String {
    rb_util::lock(&OWN_TITLES).shown(title)
}

/// `text` on one line, without double quotes, at most [`MAX_TITLE`] characters.
pub fn one_line(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| match c {
            '"' => '\'',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    rb_util::text::cut_ellipsis(&flat, MAX_TITLE)
}

/// How deep and how wide [`walk_tree`] goes.
#[derive(Clone, Copy, Debug)]
pub struct TreeLimits {
    /// Levels below the root.
    pub max_depth: usize,
    /// Nodes visited, the root included.
    pub max_nodes: usize,
}

/// Visits `root` and its descendants depth first, each with its depth, within `limits`.
/// Answers how many nodes it found and left out (not their descendants).
pub fn walk_tree<N>(
    root: N,
    limits: TreeLimits,
    children: &mut impl FnMut(&N) -> Vec<N>,
    visit: &mut impl FnMut(usize, &N),
) -> usize {
    let mut stack = vec![(0, root)];
    let mut visited = 0;
    let mut left_out = 0;
    while let Some((depth, node)) = stack.pop() {
        if visited == limits.max_nodes {
            left_out += 1 + stack.len();
            break;
        }
        visit(depth, &node);
        visited += 1;
        let below = children(&node);
        if depth == limits.max_depth {
            left_out += below.len();
            continue;
        }
        stack.extend(below.into_iter().rev().map(|child| (depth + 1, child)));
    }
    left_out
}

/// After the main window is shown or a layout rebuilt: every window of the app and its view
/// tree in the log, [`DUMP_DELAY_MS`] later (macOS; nothing elsewhere). UI thread.
pub fn schedule_dump(reason: &'static str) {
    #[cfg(target_os = "macos")]
    appkit::schedule_dump(reason);
    #[cfg(not(target_os = "macos"))]
    let _ = reason;
}

/// After an overlay of `view` was built: `expected` (the core's rectangle, `None` when hidden)
/// beside the overlay's bounds as CEF reports them (macOS; nothing elsewhere). UI thread.
pub fn overlay_built(
    view: ViewId,
    expected: Option<CellRect>,
    controller: &cef::OverlayController,
) {
    #[cfg(target_os = "macos")]
    appkit::overlay_built(view, expected, controller);
    #[cfg(not(target_os = "macos"))]
    let _ = (view, expected, controller);
}

fn flag(value: bool) -> u8 {
    u8::from(value)
}

/// `#n`, or `none` without a window.
fn number(window: Option<isize>, none: &str) -> String {
    window.map_or_else(|| none.to_owned(), |number| format!("#{number}"))
}

#[cfg(test)]
#[path = "input_diag_tests.rs"]
mod tests;
