//! The settings payloads: what `pickPath` lets the person choose, why a field was not saved.

use serde::{Deserialize, Serialize};

/// What `pickPath` lets the person choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PathKind {
    /// An existing file (an executable).
    File,
    /// An existing folder.
    Folder,
}

/// Why a field was not saved (`settingRejected`, RB-010-08).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingIssue {
    /// JSON pointer below the key (`""` for the key itself, `/2/width` in a list).
    pub path: String,
    /// The i18n key of the reason (`config.error.*`, `settings.rejected.*`).
    pub message_key: String,
}
