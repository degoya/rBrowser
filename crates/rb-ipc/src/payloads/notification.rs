//! Notifications and their severity.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A notification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    /// Severity.
    pub level: NotificationLevel,
    /// The i18n key of the text.
    pub message_key: String,
    /// Values for the text's `{name}` placeholders.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, String>,
    /// A setting to link to (opens `rbrowser://settings/<key>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings_key: Option<String>,
}

/// The severity of a notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotificationLevel {
    /// Information.
    Info,
    /// Something to look at.
    Warning,
    /// Something failed.
    Error,
    /// Something finished well (the status bar, RB-080-15).
    Success,
}
