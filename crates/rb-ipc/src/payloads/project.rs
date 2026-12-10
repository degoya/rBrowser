//! The open project's lists and state: breakpoints, the recorder, DevTools, bookmarks,
//! sessions and what the project's `checks` section turned off.

use serde::{Deserialize, Serialize};

/// A breakpoint of the config, as the shell lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakpointSummary {
    /// The id.
    pub id: String,
    /// The label (the id when the config has none).
    pub label: String,
    /// Width in CSS px, resolved: the breakpoint's own, else its device preset's viewport width
    /// (RB-010-12); `0` only for a breakpoint whose size does not resolve.
    pub width: u32,
    /// Height in CSS px, resolved as `width`.
    pub height: u32,
    /// The device preset it references.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

/// A running recording (RB-050-01).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecorderStatus {
    /// Recording or paused.
    pub phase: RecorderPhase,
    /// The recording's name.
    pub name: String,
    /// The steps so far.
    pub steps: u32,
}

/// Whether a recording takes steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecorderPhase {
    /// Steps are recorded.
    Recording,
    /// Paused: no steps until it resumes.
    Paused,
}

/// Open DevTools (RB-010-06).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevtoolsState {
    /// The inspected view.
    pub view: rb_engine::ViewId,
    /// Docked or a window.
    pub mode: rb_config::DevtoolsMode,
}

/// A project bookmark as the toolbar and the palette list it (RB-070-06).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookmarkSummary {
    /// The id.
    pub id: String,
    /// The label.
    pub label: String,
    /// The group of the toolbar list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Where it leads in the current environment; `None` for a path with no environment or
    /// start URL to put it after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Its direct shortcut, as the config writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// The path of a bookmark that follows the environment, as the config writes it; `None`
    /// for an absolute one (RB-080-48). The list shows it, `url` is where it leads now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// A session of the project (RB-020-07): `default` first, then `sessions` in config order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    /// The session id.
    pub id: String,
    /// The badge colour `#rrggbb`; `None` for `default`, which shows no badge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// What a project's `checks` section turned off over the user's settings, named in the findings
/// panel: a checked-in config may hide findings (RB-060-01, batch-2 security review).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectOff {
    /// The rules the project switched off that the user's settings would run, sorted.
    pub rules: Vec<String>,
    /// The project's ignore entries, which replace the user's.
    pub ignore: Vec<rb_config::IgnoreEntry>,
}

impl ProjectOff {
    /// Whether the project turned nothing off.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.ignore.is_empty()
    }

    /// How many rules and ignore entries.
    #[must_use]
    pub fn count(&self) -> usize {
        self.rules.len() + self.ignore.len()
    }
}
