//! Version information for Settings > About (RB-010-18).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Version information (RB-010-18). Absent engines are not installed or not started yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutInfo {
    /// rBrowser's version.
    pub version: String,
    /// The git commit of the build.
    pub commit: String,
    /// The CEF version.
    pub cef: String,
    /// The Chromium version.
    pub chromium: String,
    /// The installed Firefox's version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firefox: Option<String>,
    /// Playwright's WebKit build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webkit: Option<String>,
    /// The installed Safari's version, macOS only (RB-095-03).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safari: Option<String>,
    /// The Node runtime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// The build time, UTC; absent when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<String>,
    /// Operating system and architecture, `windows x86_64`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    /// The installed Firefox's executable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firefox_path: Option<String>,
    /// API versions by name: `plugin` (`rbrowser:plugin@0.1.0`), `configSchema`, later `mcp`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub apis: BTreeMap<String, String>,
    /// Folders by name: `data`, `local`, `logs`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dirs: BTreeMap<String, String>,
    /// How this installation updates itself; absent without a window to ask (RB-091-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updates: Option<AboutUpdates>,
}

/// The self-update as Settings > About names it (RB-090-14).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AboutUpdates {
    /// The build carries no self-update.
    NotBuilt,
    /// `updates.enabled` is off.
    Off,
    /// On; checked only when a person asks (`updates.check` off).
    Manual,
    /// On; checked at every start.
    OnStart,
}
