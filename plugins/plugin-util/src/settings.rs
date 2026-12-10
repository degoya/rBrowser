//! A plugin's settings as the host answers them (`settings.get`, JSON text by key), read at each
//! call; a key that is missing or does not read is the caller's default. Once the copies of
//! twenty plugins (RB-100-44).

use std::ops::RangeInclusive;

use rb_plugin_api::PluginHost;
use serde_json::Value;

/// The setting `key` as JSON; `None` when the host has none or it does not read.
pub fn value(host: &mut dyn PluginHost, key: &str) -> Option<Value> {
    host.setting(key)
        .and_then(|text| serde_json::from_str(&text).ok())
}

/// The setting `key` when it is a `bool`, else `default`.
pub fn flag(host: &mut dyn PluginHost, key: &str, default: bool) -> bool {
    value(host, key)
        .and_then(|value| value.as_bool())
        .unwrap_or(default)
}

/// The setting `key` when it is a whole number within `range`, else `default`.
pub fn number(
    host: &mut dyn PluginHost,
    key: &str,
    range: RangeInclusive<u64>,
    default: u64,
) -> u64 {
    value(host, key)
        .and_then(|value| value.as_u64())
        .filter(|value| range.contains(value))
        .unwrap_or(default)
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
