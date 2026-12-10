//! The Web Store extensions (RB-080-23, RB-080-30): the installed list and the prompt.

use serde::{Deserialize, Serialize};

/// What an extension prompt asks for (RB-080-23).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExtensionPromptKind {
    /// An MCP client asks to install an extension from the Web Store.
    Install,
    /// The Web Store has a newer version of an installed extension.
    Update,
    /// An MCP client asks to remove an extension installed from the Web Store (RB-080-30).
    Remove,
}

/// An extension installed from the Chrome Web Store (RB-080-30): the event
/// `webStoreExtensions` lists them for the settings' list with its Remove button.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebStoreExtension {
    /// The extension id.
    pub id: String,
    /// The manifest's name.
    pub name: String,
    /// The active version.
    pub version: String,
    /// Whether this start loaded it (a removal shows at the next start then).
    pub loaded: bool,
}

/// The question in the window before an extension from the Web Store is installed or updated
/// (RB-080-23) or removed (RB-080-30): the person's `extensionDecision` is the only way it goes
/// on. `name` and `version` are the downloaded, verified CRX's (a removal: the installed one's);
/// `currentVersion` the installed one's at an update.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionPrompt {
    /// Echoed in the `extensionDecision`.
    pub prompt_id: u32,
    /// Install, update or remove.
    pub kind: ExtensionPromptKind,
    /// The extension id.
    pub id: String,
    /// The manifest's name.
    pub name: String,
    /// The version that would be installed.
    pub version: String,
    /// The version installed now (an update).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_version: Option<String>,
}
