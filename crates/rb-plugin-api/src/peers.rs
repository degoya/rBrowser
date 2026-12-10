//! Whether another plugin is active (RB-100-46): a finding two first-party plugins could both
//! report is reported by its source only, and the other stays silent on it while the source runs
//! (`console` leaves uncaught exceptions to `error-report`, `seo` the schema.org findings to
//! `structured-data`).
//!
//! No interface of its own: the plugin asks `settings.get` for [`PLUGIN_ACTIVE_SETTING`] and the
//! other plugin's id, as it asks for [`crate::RULE_LEVELS_SETTING`]; the host answers `true` for
//! an active first-party plugin and `false` for anything else, so a plugin learns nothing about
//! the third-party plugins a person installed. A host that does not answer the key is read as
//! "not active": the plugin reports as it always did.

use crate::PluginHost;

pub use rb_plugin_types::PLUGIN_ACTIVE_SETTING;

/// Whether the plugin `id` is active, as the host answers [`PLUGIN_ACTIVE_SETTING`].
pub fn is_active(host: &mut dyn PluginHost, id: &str) -> bool {
    host.setting(&format!("{PLUGIN_ACTIVE_SETTING}{id}"))
        .is_some_and(|text| text.trim() == "true")
}

#[cfg(test)]
#[path = "peers_tests.rs"]
mod tests;
