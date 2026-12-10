//! The project's saved scripts with their state (RB-100-69): every file the app's catalogue found,
//! whether it is offered as `script_<name>` and why not - code mode off, the workspace untrusted,
//! the file invalid (with the reason) or its name a tool's already (with that tool). One list for
//! the shell (Settings > Security & Privacy, under `mcp.scripts.dir`) and for an agent
//! (`script_tools({ saved: true })`), so both see the same entries.
//!
//! Names, paths and states only: never a script's description or parameter schema. In a
//! workspace nobody trusted not even the reason a file is invalid - a head's parse error can
//! name a field of the file - so foreign content never leaves; a trusted file's reason is cut at
//! [`MAX_REASON`] characters.

use serde::Serialize;

use super::saved::{SavedScripts, Status};
use super::saved_route::is_core;
use crate::tools::plugins::PluginToolInfo;

/// The longest reason, in characters.
pub const MAX_REASON: usize = 240;

/// Whether a saved script is offered, and why not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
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

/// One saved script as the list names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    /// The file name without `.js`.
    pub name: String,
    /// The file, relative to the project, with `/`.
    pub path: String,
    /// Whether it is offered.
    pub state: State,
    /// Why an invalid file is invalid; absent in a workspace nobody trusted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The tool whose name a conflicting script has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}

/// `script_tools`' answer to `saved: true`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedList {
    /// `mcp.scripts.enabled`.
    pub enabled: bool,
    /// The workspace is trusted in the form the catalogue read.
    pub trusted: bool,
    /// Every saved script, by name.
    pub scripts: Vec<Listed>,
}

/// Every entry of `saved` with its state; a name a core tool or one of `plugins` has is a
/// conflict, as in `tools/list` ([`super::saved_route::offered_tools`]).
#[must_use]
pub fn list(saved: &SavedScripts, plugins: &[PluginToolInfo]) -> Vec<Listed> {
    let taken = |name: &str| is_core(name) || plugins.iter().any(|tool| tool.name == name);
    saved
        .entries
        .iter()
        .map(|entry| {
            let (state, reason, tool) = match saved.status(entry, taken) {
                Status::Offered => (State::Offered, None, None),
                Status::Disabled => (State::Disabled, None, None),
                Status::Untrusted => (State::Untrusted, None, None),
                Status::Invalid(reason) => (
                    State::Invalid,
                    saved
                        .trusted
                        .then(|| rb_util::text::cut_ellipsis(&reason, MAX_REASON)),
                    None,
                ),
                Status::Conflict(tool) => (State::Conflict, None, Some(tool)),
            };
            Listed {
                name: entry.name.clone(),
                path: entry.path.clone(),
                state,
                reason,
                tool,
            }
        })
        .collect()
}

/// [`list`] with the two switches beside it.
#[must_use]
pub fn answer(saved: &SavedScripts, plugins: &[PluginToolInfo]) -> SavedList {
    SavedList {
        enabled: saved.enabled,
        trusted: saved.trusted,
        scripts: list(saved, plugins),
    }
}

#[cfg(test)]
#[path = "saved_list_tests.rs"]
mod tests;
