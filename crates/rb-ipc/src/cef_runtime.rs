//! A person's own CEF runtime in Settings > Engines > Chromium (RB-100-11, `rbrowser::cef_runtime`).
//! The pages window asks `getCefRuntime` and the person confirms with `confirmCefRuntime`
//! (`path` and the SHA-256 of its `libcef.dll`, as the window showed them); both are answered
//! with `cefRuntime`, the state below. Only the pages window may send them, never MCP: a foreign
//! DLL runs inside rBrowser, which is the person's decision.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Which CEF runtime this process runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CefRuntimeKind {
    /// The runtime the package ships.
    Bundled,
    /// The person's own, from its copy under the local folder.
    Own,
}

/// Why the folder of the setting cannot start: the i18n key of the text and its arguments.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CefRuntimeProblem {
    /// The i18n key (`cefruntime.problem.version`).
    pub key: String,
    /// Values for the text's `{name}` placeholders.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, String>,
}

impl CefRuntimeProblem {
    /// The problem `key` with `args`.
    #[must_use]
    pub fn new(key: &str, args: &[(&str, &str)]) -> Self {
        Self {
            key: key.to_owned(),
            args: args
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }
}

/// What the settings show about the own CEF runtime.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CefRuntimeState {
    /// Whether this program can start an own runtime (Windows x64 from `rbrowser.exe`, macOS,
    /// Linux x64).
    pub supported: bool,
    /// The CEF version this rBrowser is built for (`158.0.6+g23f1736+chromium-158.0.8127.89`).
    pub expected: String,
    /// The runtime this process runs.
    pub running: CefRuntimeKind,
    /// The distribution folder of the own runtime that runs; absent for the bundled one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_path: Option<String>,
    /// The folder the setting names; absent when it is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Why that folder cannot start; absent when it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<CefRuntimeProblem>,
    /// The SHA-256 of the folder's `libcef.dll`, lower-case hex; absent while it is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// Whether the person confirmed this folder with this `libcef.dll`.
    pub confirmed: bool,
}

#[cfg(test)]
#[path = "cef_runtime_tests.rs"]
mod tests;
