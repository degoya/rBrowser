//! The AppKit half of the input diagnosis of the macOS main window (RB-100-20; the lines and
//! budgets are `../input_diag.rs`): the facts of a mouse-down or key-down in
//! `RbApplication::sendEvent:` ([`before`], [`after`]), of a key-window change ([`key_changed`],
//! observed from [`observe_key_changes`] on), of an overlay just built ([`overlay_built`]) and
//! of every window with its view tree ([`schedule_dump`]). Rectangles of windows are AppKit's
//! screen coordinates (points, origin bottom left), those of views the window's (`convertRect:
//! toView: nil`), so a view or window lying over the shell shows by its rectangle. Main thread
//! only.

#![allow(
    unsafe_code,
    reason = "AppKit properties objc2-app-kit 0.3 gates behind features this crate does not take (`alphaValue`, `orderedIndex`, a view's layer), a view's superview and the notification observer"
)]

use std::cell::Cell;
use std::thread::LocalKey;

use cef::{ImplOverlayController, OverlayController};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventType, NSView, NSWindow, NSWindowDidBecomeKeyNotification,
    NSWindowDidResignKeyNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSPoint, NSRect};
use rb_engine::{CellRect, ViewId};

use super::{
    Budget, DUMP_DELAY_MS, DUMP_LIMIT, EVENT_LIMIT, EventFacts, EventKind, Frame, HitStep,
    KEY_CHANGE_LIMIT, MAX_DUMP_VIEWS, MAX_HIT_CHAIN, MAX_VIEW_DEPTH, MAX_WINDOWS, OVERLAY_LIMIT,
    TARGET, TreeLimits, Turn, ViewFacts, WindowFacts, dump_header, event_line, exhausted_line,
    key_change_line, one_line, overlay_line, shown_title, view_line, walk_tree,
};

thread_local! {
    static EVENTS: Cell<Budget> = const { Cell::new(Budget::new(EVENT_LIMIT)) };
    static KEY_CHANGES: Cell<Budget> = const { Cell::new(Budget::new(KEY_CHANGE_LIMIT)) };
    static OVERLAYS: Cell<Budget> = const { Cell::new(Budget::new(OVERLAY_LIMIT)) };
    static DUMPS: Cell<Budget> = const { Cell::new(Budget::new(DUMP_LIMIT)) };
    /// Whether a dump waits to run: causes in quick succession get one.
    static DUMP_PENDING: Cell<bool> = const { Cell::new(false) };
}

/// An event's facts from before its dispatch, and the window whose first responder
/// [`after`] reads.
pub struct Pending {
    facts: EventFacts,
    responder_window: Option<Retained<NSWindow>>,
}

/// Before `sendEvent:` dispatches `event`: its facts, for the events the diagnosis logs while
/// its budget lasts.
pub fn before(main_thread: MainThreadMarker, event: &NSEvent) -> Option<Pending> {
    let kind = kind_of(event.r#type())?;
    let index = take(&EVENTS, "input events", EVENT_LIMIT)?;
    let app = NSApplication::sharedApplication(main_thread);
    let window = event.window(main_thread);
    let key_window = app.keyWindow();
    let location = event.locationInWindow();
    let facts = EventFacts {
        index,
        kind,
        location: (location.x, location.y),
        window_number: event.windowNumber(),
        target: window.as_deref().map(window_facts),
        key_window: key_window.as_deref().map(NSWindow::windowNumber),
        main_window: app.mainWindow().as_deref().map(NSWindow::windowNumber),
        app_active: app.isActive(),
        // A key-down has no point to hit.
        hit: match (kind, window.as_deref()) {
            (EventKind::Key, _) | (_, None) => Vec::new(),
            (_, Some(window)) => hit_chain(window, location),
        },
        responder_before: None,
        responder_after: None,
    };
    // A key-down without a window goes to the key window's first responder.
    let responder_window = window.or(key_window);
    let mut pending = Pending {
        facts,
        responder_window,
    };
    pending.facts.responder_before = responder(pending.responder_window.as_deref());
    Some(pending)
}

/// After `sendEvent:` dispatched the event: its line, with the first responder it left.
pub fn after(mut pending: Pending) {
    pending.facts.responder_after = responder(pending.responder_window.as_deref());
    tracing::info!(target: TARGET, "{}", event_line(&pending.facts));
}

/// Observes every window's key changes from now on, `app` the observer: `app` must answer
/// `rbWindowDidBecomeKey:` and `rbWindowDidResignKey:` (`RbApplication`) and live as long as
/// the process (the shared application).
pub fn observe_key_changes(app: &NSApplication) {
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: the observer is the shared application, an `RbApplication` (the caller checked)
    // that answers both selectors with a notification argument and is never released; the
    // names are AppKit's constants; nil observes every window.
    unsafe {
        center.addObserver_selector_name_object(
            app,
            sel!(rbWindowDidBecomeKey:),
            Some(NSWindowDidBecomeKeyNotification),
            None,
        );
        center.addObserver_selector_name_object(
            app,
            sel!(rbWindowDidResignKey:),
            Some(NSWindowDidResignKeyNotification),
            None,
        );
    }
}

/// A window became key (`became`) or resigned it.
pub fn key_changed(notification: &NSNotification, became: bool) {
    // An NSWindow is read on the main thread only. AppKit posts its key notifications there;
    // one posted from another thread is not read as a window, nor counted.
    if MainThreadMarker::new().is_none() {
        return;
    }
    if take(&KEY_CHANGES, "key-window changes", KEY_CHANGE_LIMIT).is_none() {
        return;
    }
    let object = notification.object();
    let Some(window) = object
        .as_deref()
        .and_then(AnyObject::downcast_ref::<NSWindow>)
    else {
        return;
    };
    tracing::info!(target: TARGET, "{}", key_change_line(became, &window_facts(window)));
}

/// An overlay of `view` was built: the core's rectangle beside CEF's.
pub fn overlay_built(view: ViewId, expected: Option<CellRect>, controller: &OverlayController) {
    if take(&OVERLAYS, "overlays", OVERLAY_LIMIT).is_none() {
        return;
    }
    let line = overlay_line(
        &view.to_string(),
        expected.map(Frame::from),
        Frame::from(&controller.bounds()),
        Frame::from(&controller.bounds_in_screen()),
        controller.is_visible() != 0,
        controller.is_drawn() != 0,
    );
    tracing::info!(target: TARGET, "{line}");
}

/// Dumps the windows [`DUMP_DELAY_MS`] from now, unless a dump waits already.
pub fn schedule_dump(reason: &'static str) {
    if DUMP_PENDING.with(|pending| pending.replace(true)) {
        return;
    }
    super::super::task::on_ui_after(DUMP_DELAY_MS, move || {
        DUMP_PENDING.with(|pending| pending.set(false));
        dump(reason);
    });
}

/// Every window of the app, then the view trees of the visible ones.
fn dump(reason: &str) {
    let Some(index) = take(&DUMPS, "window dumps", DUMP_LIMIT) else {
        return;
    };
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let windows = NSApplication::sharedApplication(main_thread)
        .windows()
        .to_vec();
    let events = EVENTS.with(|budget| budget.get().seen());
    tracing::info!(target: TARGET, "{}", dump_header(reason, index, windows.len(), events));
    let listed = &windows[..windows.len().min(MAX_WINDOWS)];
    for window in listed {
        tracing::info!(target: TARGET, "{}", window_facts(window));
    }
    let mut room = MAX_DUMP_VIEWS;
    for window in listed.iter().filter(|window| window.isVisible()) {
        let number = window.windowNumber();
        let Some(content) = window.contentView() else {
            continue;
        };
        if room == 0 {
            tracing::info!(target: TARGET, "#{number} views left out: the dump's lines are spent");
            continue;
        }
        let limits = TreeLimits {
            max_depth: MAX_VIEW_DEPTH,
            max_nodes: room,
        };
        let mut lines = 0;
        let left_out = walk_tree(
            content,
            limits,
            &mut |view: &Retained<NSView>| view.subviews().to_vec(),
            &mut |depth, view: &Retained<NSView>| {
                let line = view_line(depth, &view_facts(view));
                tracing::info!(target: TARGET, "#{number} {line}");
                lines += 1;
            },
        );
        room = room.saturating_sub(lines);
        if left_out > 0 {
            tracing::info!(target: TARGET, "#{number} {left_out} views left out");
        }
    }
}

/// Counts one occurrence against `budget`: its 1-based count while it may be logged; past the
/// limit `None`, and once the line that says so.
fn take(budget: &'static LocalKey<Cell<Budget>>, what: &str, limit: u32) -> Option<u32> {
    let turn = budget.with(|cell| {
        let mut next = cell.get();
        let turn = next.next();
        cell.set(next);
        turn
    });
    match turn {
        Turn::Log(index) => Some(index),
        Turn::Exhausted => {
            tracing::info!(target: TARGET, "{}", exhausted_line(what, limit));
            None
        }
        Turn::Quiet => None,
    }
}

fn kind_of(kind: NSEventType) -> Option<EventKind> {
    match kind {
        NSEventType::LeftMouseDown => Some(EventKind::LeftMouse),
        NSEventType::RightMouseDown => Some(EventKind::RightMouse),
        NSEventType::OtherMouseDown => Some(EventKind::OtherMouse),
        NSEventType::KeyDown => Some(EventKind::Key),
        _ => None,
    }
}

/// The view `window`'s content view hits at `location` (window coordinates), then its
/// superviews up to the content view.
fn hit_chain(window: &NSWindow, location: NSPoint) -> Vec<HitStep> {
    let Some(content) = window.contentView() else {
        return Vec::new();
    };
    let mut steps = Vec::new();
    let mut next = content.hitTest(location);
    while let Some(view) = next {
        steps.push(HitStep {
            class: class_name(&view),
            frame: in_window(&view),
        });
        if steps.len() == MAX_HIT_CHAIN || std::ptr::eq::<NSView>(&*view, &*content) {
            break;
        }
        // SAFETY: the superview comes back retained at once, and nothing changes the view
        // tree on this thread while the chain is read.
        next = unsafe { view.superview() };
    }
    steps
}

fn window_facts(window: &NSWindow) -> WindowFacts {
    // SAFETY: NSWindow's `alphaValue` is a CGFloat (an f64 on the 64-bit Macs), its
    // `orderedIndex` an NSInteger.
    let (alpha, order): (f64, isize) = unsafe {
        (
            msg_send![window, alphaValue],
            msg_send![window, orderedIndex],
        )
    };
    let children = window.childWindows().map_or_else(Vec::new, |children| {
        children
            .to_vec()
            .iter()
            .map(|child| child.windowNumber())
            .collect()
    });
    WindowFacts {
        number: window.windowNumber(),
        class: class_name(window),
        title: shown_title(&window.title().to_string()),
        frame: frame(window.frame()),
        level: window.level(),
        order,
        visible: window.isVisible(),
        key: window.isKeyWindow(),
        main: window.isMainWindow(),
        can_key: window.canBecomeKeyWindow(),
        ignores_mouse: window.ignoresMouseEvents(),
        alpha,
        parent: window.parentWindow().map(|parent| parent.windowNumber()),
        children,
    }
}

fn view_facts(view: &NSView) -> ViewFacts {
    // SAFETY: NSView's `alphaValue` is a CGFloat (an f64 on the 64-bit Macs); its `layer` a
    // CALayer or nil, and a CALayer's `opacity` a float.
    let (alpha, layer): (f64, Option<Retained<AnyObject>>) =
        unsafe { (msg_send![view, alphaValue], msg_send![view, layer]) };
    let layer_opacity = layer.map(|layer| -> f32 {
        // SAFETY: as above, `opacity` of the CALayer just read.
        unsafe { msg_send![&*layer, opacity] }
    });
    ViewFacts {
        class: class_name(view),
        frame: in_window(view),
        hidden: view.isHidden(),
        alpha,
        layer_opacity,
        subviews: view.subviews().len(),
    }
}

/// The first responder of `window`, by its class.
fn responder(window: Option<&NSWindow>) -> Option<String> {
    window
        .and_then(NSWindow::firstResponder)
        .map(|responder| class_name(&responder))
}

fn class_name(object: &AnyObject) -> String {
    one_line(&object.class().name().to_string_lossy())
}

/// `view`'s bounds in its window's coordinates.
fn in_window(view: &NSView) -> Frame {
    frame(view.convertRect_toView(view.bounds(), None))
}

fn frame(rect: NSRect) -> Frame {
    Frame {
        x: rect.origin.x,
        y: rect.origin.y,
        width: rect.size.width,
        height: rect.size.height,
    }
}
