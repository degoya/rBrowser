//! The payloads of the shell <-> core messages (`messages/`): what the answers and events
//! carry. Mirrored in `ui/src/ipc/protocol.ts` like the messages. One module per topic,
//! re-exported here.

mod about;
mod analyzer;
mod commands;
mod extensions;
mod notification;
mod project;
mod settings;
mod trust;

pub use about::{AboutInfo, AboutUpdates};
pub use analyzer::{
    AnalyzerHint, BoundaryKind, BreakpointProposal, DetectedBreakpoint, ProposedBreakpoint,
    StylesheetSource,
};
pub use commands::{BindingCheck, CommandInfo};
pub use extensions::{ExtensionPrompt, ExtensionPromptKind, WebStoreExtension};
pub use notification::{Notification, NotificationLevel};
pub use project::{
    BookmarkSummary, BreakpointSummary, DevtoolsState, ProjectOff, RecorderPhase, RecorderStatus,
    SessionInfo,
};
pub use settings::{PathKind, SettingIssue};
pub use trust::{
    PluginGrantDetails, TrustDecision, TrustInfo, TrustPrompt, TrustStatus, TrustedProject,
};
