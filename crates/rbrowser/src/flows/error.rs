//! Why a flow does not run, with a stable code for MCP and the CLI, and as a [`CoreError`] the
//! shell shows in the person's language (RB-110-19).

use rb_ipc::core_error_codes::{IO_FAILED, NO_PROJECT};
use rb_ipc::{CoreError, CoreToShell, NotificationLevel};

/// The trust dialog, as every refusal of an untrusted workspace names it.
pub const TRUST_HINT: &str = "open Workspace trust in rBrowser (command trust.show, Ctrl+Shift+Space , T) and trust the project";

/// Why a flow does not run or cannot be listed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FlowError {
    /// No project is open.
    #[error("no project is open")]
    NoProject,
    /// The workspace is not trusted (K9): flows are listed, never run.
    #[error("the flows of this project are blocked until its workspace is trusted: {TRUST_HINT}")]
    Untrusted,
    /// `automation.flows.dir` leaves the protected folder.
    #[error(
        "automation.flows.dir {0:?} must be .rbrowser/flows or a folder inside it (workspace trust covers only that folder)"
    )]
    BadDir(String),
    /// Not a flow name.
    #[error("{0:?} is no flow name (letters, digits, - _ and . only)")]
    BadName(String),
    /// No such flow.
    #[error("there is no flow {name:?}; the project has: {}", list_or_none(.known))]
    NotFound {
        /// The name asked for.
        name: String,
        /// The flows the project has.
        known: Vec<String>,
    },
    /// No flow named, and the project has none or several.
    #[error("name the flow to run; the project has: {}", list_or_none(.0))]
    NoName(Vec<String>),
    /// No view to run in.
    #[error("no view to run the flow in: {0}")]
    NoViews(String),
    /// A flow runs already.
    #[error("the flow {0:?} is running; wait for it or cancel it (flows.cancel)")]
    Busy(String),
    /// A recording takes steps: the flow's navigations would become its steps (RB-090-71).
    #[error(
        "the recording {0:?} is running: stop it (recorder.stop) or pause it before a flow runs, or it records the flow's navigations as its own steps"
    )]
    Recording(String),
    /// No flow ran yet (`flows.rerun_last`, `flows.open_results`).
    #[error("no flow ran yet")]
    NothingYet,
    /// A file could not be read or written.
    #[error("{0}")]
    Io(String),
    /// The Node sidecar failed.
    #[error("the Node sidecar failed: {0}")]
    Sidecar(String),
    /// The views' CDP endpoints could not be opened.
    #[error("the views could not be reached: {0}")]
    Proxy(String),
}

impl FlowError {
    /// The stable code of MCP answers.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoProject => "flows.no_project",
            Self::Untrusted => "flows.untrusted",
            Self::BadDir(_) => "flows.bad_dir",
            Self::BadName(_) | Self::NotFound { .. } | Self::NoName(_) => "flows.not_found",
            Self::NoViews(_) => "flows.no_views",
            Self::Busy(_) => "flows.busy",
            Self::Recording(_) => "flows.recording",
            Self::NothingYet => "flows.nothing_yet",
            Self::Io(_) => "flows.io",
            Self::Sidecar(_) => "flows.sidecar",
            Self::Proxy(_) => "flows.proxy",
        }
    }

    /// The setting that decides it, if one does.
    pub fn settings_key(&self) -> Option<&'static str> {
        match self {
            Self::BadDir(_) => Some("automation.flows.dir"),
            Self::Sidecar(_) => Some("engines.nodePath"),
            _ => None,
        }
    }
}

impl FlowError {
    /// The error as the shell shows it: an `errors.flows.*` key with its names, the English text
    /// (masked) beside it.
    pub fn core_error(&self) -> CoreError {
        let message = rb_diag::redact(&self.to_string());
        let coded = |code: &str| CoreError::new(code, message.clone());
        let names = |code: &str, none: &str, known: &[String]| {
            if known.is_empty() {
                coded(none)
            } else {
                coded(code).with(
                    "known",
                    rb_i18n::format_list(known, rb_i18n::ListStyle::Unit),
                )
            }
        };
        match self {
            Self::NoProject => coded(NO_PROJECT),
            Self::Untrusted => coded("errors.flows.untrusted"),
            Self::BadDir(dir) => coded("errors.flows.bad_dir").with("dir", dir.as_str()),
            Self::BadName(name) => coded("errors.flows.bad_name").with("name", name.as_str()),
            Self::NotFound { name, known } => names(
                "errors.flows.not_found",
                "errors.flows.not_found_none",
                known,
            )
            .with("name", name.as_str()),
            Self::NoName(known) => {
                names("errors.flows.no_name", "errors.flows.no_name_none", known)
            }
            Self::NoViews(detail) => {
                coded("errors.flows.no_views").with("detail", rb_diag::redact(detail))
            }
            Self::Busy(name) => coded("errors.flows.busy").with("name", name.as_str()),
            Self::Recording(name) => coded("errors.flows.recording").with("name", name.as_str()),
            Self::NothingYet => coded("errors.flows.nothing_yet"),
            Self::Io(detail) => coded(IO_FAILED).with("detail", rb_diag::redact(detail)),
            Self::Sidecar(detail) => {
                coded("errors.flows.sidecar").with("detail", rb_diag::redact(detail))
            }
            Self::Proxy(detail) => {
                coded("errors.flows.proxy").with("detail", rb_diag::redact(detail))
            }
        }
    }

    /// The `error` argument of a notice and its coded form (`error@code`).
    pub fn notice_args(&self) -> [(&'static str, String); 2] {
        let error = self.core_error();
        let coded = error.coded_value();
        [("error", error.message), (ERROR_CODED_ARG, coded)]
    }
}

/// The notice of a flow that could not run: `key` with the flow's name and `error`, coded.
pub(super) fn error_notice(
    key: &str,
    flow: (&'static str, String),
    error: &FlowError,
) -> CoreToShell {
    let [text, coded] = error.notice_args();
    super::app::notification(NotificationLevel::Error, key, &[flow, text, coded])
}

/// The notice argument of a flow error's coded form (`rb_ipc::CODED_ARG_SUFFIX`).
const ERROR_CODED_ARG: &str = "error@code";

fn list_or_none(names: &[String]) -> String {
    if names.is_empty() {
        "none".to_owned()
    } else {
        names.join(", ")
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
