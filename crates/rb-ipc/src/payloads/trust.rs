//! Workspace trust (RB-010-09): the decision, the prompt, the open project's trust and the
//! trusted projects.

use std::collections::BTreeMap;

use rb_config::trust::BlockedItem;
use serde::{Deserialize, Serialize};

/// A workspace-trust decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrustDecision {
    /// Trust the project: headers, extensions, plugins and flows apply.
    Trust,
    /// Open it restricted: nothing trust-gated applies.
    Restricted,
}

/// The trust question for a project (RB-010-09): the banner lists `blocked`, the dialog
/// details them (with a project plugin's capabilities, looked up by its path).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustPrompt {
    /// Echoed in the `trustDecision`.
    pub prompt_id: u32,
    /// The project root.
    pub project_root: String,
    /// What stays blocked until the person trusts the project.
    pub blocked: Vec<BlockedItem>,
}

/// The answer of `getTrust` / `revokeTrust` (RB-010-09).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustInfo {
    /// The open project's trust; `None` without a project.
    pub current: Option<TrustStatus>,
    /// Every trusted project, for Settings > Security > Workspace trust.
    pub projects: Vec<TrustedProject>,
}

/// The trust of the open project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustStatus {
    /// The project root.
    pub project_root: String,
    /// Trusted in its current form.
    pub trusted: bool,
    /// Its protected parts; blocked while not trusted.
    pub blocked: Vec<BlockedItem>,
    /// The capabilities each project plugin's manifest declares (`views`, `http`, ...), by its
    /// blocked item's path: what the dialog shows before the person trusts (Charge 6).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plugin_capabilities: BTreeMap<String, Vec<String>>,
    /// The details of what each project plugin's manifest asks for, by the same path: the
    /// dialog shows them and highlights the risky ones (review finding M1 of Charge 6).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plugin_grants: BTreeMap<String, PluginGrantDetails>,
}

/// What a project plugin's manifest asks for in detail, read without trusting it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginGrantDetails {
    /// `evaluate`: scripts in the views - full control of the page, its network included.
    pub evaluate: bool,
    /// `cdp.domains`.
    pub cdp_domains: Vec<String>,
    /// `cdp.window_image`: the view's window image without a clip (the colour picker); shown so
    /// a consent covers it (security review RB-091-01, M1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub window_image: bool,
    /// `project-read.globs`.
    pub project_globs: Vec<String>,
    /// `project-write.globs`: the project files it may change (RB-110-13).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub write_globs: Vec<String>,
    /// `sidecar.methods`.
    pub sidecar_methods: Vec<String>,
    /// `http.rate_limit_per_second`; `None` without `http`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_rate_per_second: Option<u32>,
    /// `[[page_scripts]]`: each `run_at` once (`document-start`, `document-end`,
    /// `document-idle`) - scripts in every view's isolated world, the page's DOM in their hands
    /// (security review RB-090-06, S2); empty without page scripts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub page_scripts: Vec<String>,
    /// What the dialog highlights: `evaluate`, `cdp:<Domain>` for a domain that controls the
    /// page or reads its traffic, and the capabilities `network-rules`, `console-logs`,
    /// `sidecar`, `project-write` and `consent-probe`.
    pub risky: Vec<String>,
}

/// A trusted project of the trust store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedProject {
    /// The project root.
    pub root: String,
    /// When it was trusted, RFC 3339 UTC.
    pub decided_at: String,
}
