//! The user settings keys of the Advanced category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key, protected};

/// The Advanced category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    // Throttling, the memory warning (RB-020-09) and the timing counters (RB-090-32).
    key(
        "performance.memoryWarningMb",
        Category::Advanced,
        "experimental",
    ),
    key("performance.counters", Category::Advanced, "diagnostics"),
    // Logging (RB-010-10, `rb_diag::LogSettings`): a raised level logs MCP payloads, not MCP's.
    protected("logs.level", Category::Advanced, "log-level"),
    key("logs.crashDumpsInBundle", Category::Advanced, "diagnostics"),
];
