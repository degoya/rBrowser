//! The saved scripts' list in Settings > Security & Privacy (RB-100-69), under
//! `mcp.scripts.dir`: `{ "type": "savedScripts", "request": { "op": "watch", "requestId": n } }`
//! from the pages window only, answered with `ack`; the list follows as a `savedScripts` event
//! with the same number, and again whenever it changes (a file added, changed or removed, code
//! mode or the trust switched, a plugin tool taking a name) until `unwatch`, a newer `watch` or
//! the core's lease ends.
//!
//! Each entry names a file and whether MCP offers it as `script_<name>` - never a script's
//! description or schema, and in a workspace nobody trusted not the reason a file is invalid.
//! The entries are those of `script_tools({ saved: true })`.

use serde::{Deserialize, Serialize};

/// A request of the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SavedScriptsRequest {
    /// Sends the list now and again whenever it changes.
    Watch {
        /// The page's number of this request; every list it gets carries it back.
        request_id: u32,
    },
    /// The page is gone: no more lists for `request_id`.
    Unwatch {
        /// The number of the `watch` to end.
        request_id: u32,
    },
}

impl SavedScriptsRequest {
    /// The page's number of this request.
    #[must_use]
    pub const fn request_id(&self) -> u32 {
        match self {
            Self::Watch { request_id } | Self::Unwatch { request_id } => *request_id,
        }
    }
}

/// Whether MCP offers a saved script, and why not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SavedScriptState {
    /// Listed as `script_<name>`.
    Offered,
    /// `mcp.scripts.enabled` is off.
    Disabled,
    /// The workspace is not trusted.
    Untrusted,
    /// The file is no valid saved script.
    Invalid,
    /// Its name or `script_<name>` is a core or plugin tool's already.
    Conflict,
}

/// One saved script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedScriptEntry {
    /// The file name without `.js`.
    pub name: String,
    /// The file, relative to the project, with `/`.
    pub path: String,
    /// Whether it is offered.
    pub state: SavedScriptState,
    /// Why an invalid file is invalid (English, from the parser); absent in a workspace nobody
    /// trusted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The tool whose name a conflicting script has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}

/// The list, as a `savedScripts` event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedScriptsList {
    /// The `watch` it answers.
    pub request_id: u32,
    /// `mcp.scripts.enabled`.
    pub enabled: bool,
    /// The workspace is trusted in the form the files were read.
    pub trusted: bool,
    /// `mcp.scripts.dir`.
    pub dir: String,
    /// `mcp.scripts.dir` is no folder inside `.rbrowser/scripts` reached without a link: no
    /// script is read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bad_dir: bool,
    /// Every saved script, by name.
    pub scripts: Vec<SavedScriptEntry>,
}

#[cfg(test)]
#[path = "saved_scripts_tests.rs"]
mod tests;
