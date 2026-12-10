//! The user settings keys of the Devtools category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key};

/// The Devtools category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    key("devtools.mode", Category::Devtools, "devtools"),
    key("devtools.followActiveView", Category::Devtools, "devtools"),
    // The dock's size, set by its splitter (RB-010-06).
    key("devtools.dockHeight", Category::Devtools, "devtools"),
    key("devtools.dockWidth", Category::Devtools, "devtools"),
    // The hosted frontend's screencast, off by default (RB-080-21).
    key("devtools.screencast", Category::Devtools, "devtools"),
    // Web Vitals and resources per view (RB-060-10).
    key("vitals.enabled", Category::Devtools, "web-vitals"),
    key("vitals.thresholds", Category::Devtools, "web-vitals"),
    key("resources.enabled", Category::Devtools, "web-vitals"),
    key("resources.ramWarnMb", Category::Devtools, "web-vitals"),
    key("resources.cpuWarnPercent", Category::Devtools, "web-vitals"),
    // "Inspect element" opens closed DevTools (RB-080-45).
    key("devtools.openOnInspect", Category::Devtools, "devtools"),
    // The Vue and React DevTools backends in the views' pages (RB-080-24).
    key(
        "frameworkDevtools.vue",
        Category::Devtools,
        "framework-devtools",
    ),
    key(
        "frameworkDevtools.react",
        Category::Devtools,
        "framework-devtools",
    ),
];
