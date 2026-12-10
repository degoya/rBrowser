//! The user settings keys of the Breakpoints category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key};

/// The Breakpoints category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    key(
        "devices.replaceDefaults",
        Category::Breakpoints,
        "device-presets",
    ),
    key("devices.items", Category::Breakpoints, "device-presets"),
];
