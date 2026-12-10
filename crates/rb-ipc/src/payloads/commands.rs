//! The command payloads: the palette's, which-key overlay's and shortcut editor's command list
//! and the check of a binding.

use rb_commands::{Group, McpCoverage};
use serde::{Deserialize, Serialize};

/// Whether a binding may be recorded for a command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BindingCheck {
    /// The binding fits.
    pub ok: bool,
    /// Why not: the i18n key (`shortcuts.reserved.*`, `shortcuts.rejected.*`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
    /// The command that holds the binding already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<String>,
}

/// One command for the palette, the which-key overlay and the shortcut editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandInfo {
    /// The command id.
    pub id: String,
    /// The i18n key of its title.
    pub title_key: String,
    /// The leader group.
    pub group: Group,
    /// The effective bindings in text form.
    pub bindings: Vec<String>,
    /// The default bindings in text form (what "reset" restores).
    pub default_bindings: Vec<String>,
    /// Whether the user changed the bindings.
    pub changed: bool,
    /// The MCP mapping: `{"covered": "<tool>"}` or `{"omitted": "<reason>"}`.
    pub mcp: McpCoverage,
    /// Default bindings left unbound because they were reserved or taken (a plugin's,
    /// `shortcuts.notice.binding_dropped`); the editor names them (RB-060-11).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped_defaults: Vec<String>,
}
