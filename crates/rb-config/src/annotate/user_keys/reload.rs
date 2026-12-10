//! The user settings keys of the Reload category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key, protected};

/// The Reload category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    key("reload.pollingFallback", Category::Reload, "polling"),
    key("reload.pollIntervalMs", Category::Reload, "polling"),
    key("reload.intervalPauseSec", Category::Reload, "interval"),
    // WSL (RB-030-04): the helper path names a program rBrowser runs.
    protected("wsl.helperPath", Category::Reload, "wsl-watcher"),
    key("wsl.distro", Category::Reload, "wsl-watcher"),
];
