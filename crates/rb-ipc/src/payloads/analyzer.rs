//! The breakpoint analyser's proposal, the wizard's content (RB-010-13, RB-030-07).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Which side of a media-query boundary a detected breakpoint is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BoundaryKind {
    /// `min-width` (or `width >=`): the layout changes at `width`.
    Min,
    /// `max-width` (or `width <=`): the layout changes at `width` + 1.
    Max,
}

/// A CSS breakpoint the analyser found (RB-010-13).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedBreakpoint {
    /// The boundary in CSS px, after merging (`analyzer.mergeTolerancePx`).
    pub width: u32,
    /// `min-width` or `max-width`.
    pub kind: BoundaryKind,
    /// The framework's name for it (`md`), when one was recognised.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// How many media queries use it.
    pub count: u32,
    /// The project file that declares it and its name there (`tailwind.config.js: md`), from
    /// the static source (RB-030-07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Declared only by a variable's name (`$bp-md`): the weaker, heuristic source.
    #[serde(default)]
    pub heuristic: bool,
}

/// Something the analyser's static source could not read (RB-030-07): a call, a variable, a
/// range or a raw query in a project file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzerHint {
    /// The project file, relative to the root.
    pub path: String,
    /// The plugin's i18n key (`plugin.breakpoint-analyzer.hints.dynamic`).
    pub key: String,
    /// Its parameters (`path`, `name`).
    #[serde(default)]
    pub params: BTreeMap<String, String>,
}

/// The analyser's proposal, the wizard's content (RB-010-13).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakpointProposal {
    /// Echoed in `applyBreakpoints`.
    pub proposal_id: u32,
    /// The project has breakpoints already: the wizard shows only the new ones as a diff.
    pub existing: bool,
    /// The boundaries found, by width.
    pub detected: Vec<DetectedBreakpoint>,
    /// The stylesheets read, with the number of media queries in each.
    pub sources: Vec<StylesheetSource>,
    /// The proposed breakpoints, by width.
    pub breakpoints: Vec<ProposedBreakpoint>,
    /// What the static source could not read (RB-030-07).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<AnalyzerHint>,
}

/// One stylesheet the analyser read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StylesheetSource {
    /// The stylesheet's URL (inline sheets: the page URL with `#inline-<n>`).
    pub url: String,
    /// Media queries in it.
    pub count: u32,
}

/// One proposed breakpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposedBreakpoint {
    /// The id it gets (`md`, `w768`).
    pub id: String,
    /// The label.
    pub label: String,
    /// Width in CSS px.
    pub width: u32,
    /// Height in CSS px.
    pub height: u32,
    /// Not in the config yet.
    pub is_new: bool,
}
