//! A finding as a plugin's MCP tool and panel answer it: the fields every such answer carries,
//! which each plugin extends by its own (`url`, `selector`, `data`, ...). Once the copies of
//! `plugins/fonts`, `plugins/security-headers`, `plugins/pwa-check`, `plugins/network-panel` and
//! `plugins/outline` (RB-100-44).

use rb_plugin_api::Finding;
use serde_json::{Map, Value, json};

/// The finding's parameters as an object of strings.
#[must_use]
pub fn params(finding: &Finding) -> Map<String, Value> {
    finding
        .params
        .iter()
        .map(|(key, value)| (key.clone(), Value::String(value.clone())))
        .collect()
}

/// `rule`, `severity`, `message`, `params`, `view` and `path` of the finding.
#[must_use]
pub fn to_json(finding: &Finding) -> Map<String, Value> {
    let mut object = Map::new();
    object.insert("rule".to_owned(), json!(finding.rule));
    object.insert("severity".to_owned(), json!(finding.severity.as_str()));
    object.insert("message".to_owned(), json!(finding.message));
    object.insert("params".to_owned(), Value::Object(params(finding)));
    object.insert("view".to_owned(), json!(finding.view));
    object.insert("path".to_owned(), json!(finding.path));
    object
}

/// The finding's `data` read as JSON; `None` without one or when it does not read.
#[must_use]
pub fn data(finding: &Finding) -> Option<Value> {
    finding
        .data
        .as_deref()
        .and_then(|data| serde_json::from_str(data).ok())
}

#[cfg(test)]
#[path = "finding_tests.rs"]
mod tests;
