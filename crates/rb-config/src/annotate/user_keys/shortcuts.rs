//! The user settings keys of the Shortcuts category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key};

/// The Shortcuts category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    key(
        "shortcuts.leaderTimeoutMs",
        Category::Shortcuts,
        "behaviour",
    ),
    key(
        "shortcuts.disableInDevtools",
        Category::Shortcuts,
        "behaviour",
    ),
    key("shortcuts.bindings", Category::Shortcuts, "bindings"),
    // The command palette (RB-060-11).
    key(
        "palette.recentCount",
        Category::Shortcuts,
        "command-palette",
    ),
    key(
        "palette.showDescriptions",
        Category::Shortcuts,
        "command-palette",
    ),
    key("palette.prefixes", Category::Shortcuts, "command-palette"),
    key(
        "breakpointShortcuts.newViewModifier",
        Category::Shortcuts,
        "behaviour",
    ),
    key(
        "breakpointShortcuts.overlayMs",
        Category::Shortcuts,
        "behaviour",
    ),
];
