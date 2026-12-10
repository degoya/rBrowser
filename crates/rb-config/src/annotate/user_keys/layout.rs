//! The user settings keys of the Layout category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key};

/// The Layout category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    // Zoom and focus mode of the grid (RB-010-12).
    key("grid.fitToWindow", Category::Layout, "zoom"),
    key("grid.defaultZoom", Category::Layout, "zoom"),
    key("focusMode.arrowKeys", Category::Layout, "focus-mode"),
    // The toolbar keeps the focus while the arrow keys step (RB-080-17).
    key("focusMode.keepFocus", Category::Layout, "focus-mode"),
    // Horizontal, split and canvas (RB-080-04).
    key("layoutModes.snap", Category::Layout, "modes"),
    key("layoutModes.minimap", Category::Layout, "modes"),
    key("layoutModes.minimapPosition", Category::Layout, "modes"),
    key("layoutModes.horizontalHeight", Category::Layout, "modes"),
    key("layoutModes.splitStep", Category::Layout, "modes"),
    // The status bar at the bottom of the window (RB-080-15).
    key("ui.statusBar.visible", Category::Layout, "status-bar"),
    key(
        "ui.statusBar.infoTimeoutSec",
        Category::Layout,
        "status-bar",
    ),
    key("ui.statusBar.historySize", Category::Layout, "status-bar"),
    key("layoutModes.spacePan", Category::Layout, "modes"),
    key("layoutModes.savePresetTo", Category::Layout, "modes"),
    // The active view's label strip in the accent colour (RB-080-04).
    key("ui.highlightActiveView", Category::Layout, "grid"),
    // The engine badge at the right end of every label strip (RB-080-33).
    key("ui.engineBadge", Category::Layout, "grid"),
    // A view in a window of its own (RB-080-14).
    key("popOut.keepPlaceholder", Category::Layout, "pop-out"),
    key("popOut.fitToScreen", Category::Layout, "pop-out"),
    key("popOut.rememberBounds", Category::Layout, "pop-out"),
    // Throttling, the memory warning (RB-020-09) and the timing counters (RB-090-32).
    key("performance.throttleHidden", Category::Layout, "grid"),
    key("performance.inactiveFps", Category::Layout, "grid"),
    // The page's context menu (RB-080-43), beside the grid's other switches.
    key("ui.pageContextMenu", Category::Layout, "grid"),
    // Its Emulation submenu (RB-080-49), directly behind its parent switch.
    key("ui.pageContextMenuEmulation", Category::Layout, "grid"),
    // The menus of the label strips, the canvas board and the "+" button (RB-080-41).
    key("ui.viewContextMenu", Category::Layout, "grid"),
    // The footer under every view (RB-080-44), beside the grid's other switches.
    key("ui.viewFooter.visible", Category::Layout, "grid"),
    key("ui.viewFooter.fields", Category::Layout, "grid"),
    // The footer's own analysis of a loaded page (RB-080-47).
    key("ui.viewFooter.analyze", Category::Layout, "grid"),
    // What the "New size..." picker lists (RB-080-46).
    key("ui.newViewSize.devices", Category::Layout, "grid"),
    // The canvas's wheel zoom and middle-button pan (RB-080-50), beside `layoutModes.spacePan`.
    key("layoutModes.wheelZoom", Category::Layout, "modes"),
    key("layoutModes.middleButtonPan", Category::Layout, "modes"),
    // Canvas views that reach past the grid area's edge (RB-080-55), beside the other canvas keys.
    key("layoutModes.showPartialViews", Category::Layout, "modes"),
    // The footer in a narrow view and where its text stands (RB-080-53).
    key("ui.viewFooter.wrap", Category::Layout, "grid"),
    key("ui.viewFooter.align", Category::Layout, "grid"),
    // The canvas zoom in the status bar (RB-080-94), beside the bar's other keys.
    key("ui.statusBar.canvasZoom", Category::Layout, "status-bar"),
    // The page zoom inside a view (RB-090-20), beside the grid's zoom.
    key("views.pageZoom.keys", Category::Layout, "zoom"),
    key("views.pageZoom.wheel", Category::Layout, "zoom"),
    key("views.pageZoom.sync", Category::Layout, "zoom"),
    key("views.pageZoom.keepOnReload", Category::Layout, "zoom"),
    // The vitals bar under every view (RB-090-71, the label strip's vitals of RB-090-27 before),
    // beside the breakpoint bar's keys; what the label strips show beside the name (RB-090-27).
    key("ui.viewFooter.vitals", Category::Layout, "grid"),
    // The Lighthouse bar below the vitals bar (RB-090-73).
    key("ui.viewFooter.lighthouse", Category::Layout, "grid"),
    key("ui.cellLabel.engineStatus", Category::Layout, "grid"),
    key("ui.cellLabel.address", Category::Layout, "grid"),
    // The address field of a decoupled view's label strip (RB-092-03).
    key("ui.cellLabel.addressEditable", Category::Layout, "grid"),
    // An action's error at the top as well (RB-094-20), beside the status bar's keys.
    key(
        "ui.notifications.errorToast",
        Category::Layout,
        "status-bar",
    ),
];
