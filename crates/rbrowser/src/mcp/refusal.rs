//! What MCP may not run (RB-100-36): one check for every command `CoreBackend::run_command` is
//! asked for, derived from the command's MCP coverage in the one registry - so a new protected
//! command is refused by its `omitted(...)` reason, without a line of code here.
//!
//! The classes of an `omitted` reason, as the coverage table writes them, and what they decide:
//!
//! - `ui-only` and `display` (`display only`, `display switch`) are a display or UI affordance:
//!   MCP may run them - `canvas_zoom` "fit" runs `layout.zoom_to_fit` - and rebind their
//!   shortcuts ([`super::shortcuts::rebindable`]).
//! - `protected:`, `secrets:`, `human-only:` - and every other reason: a person's decision or
//!   dialog, a download only the person starts, a file manager, an internal process, a setting
//!   a settings tool writes, a reason of no known kind. Security first: what is not known to be
//!   a display or UI affordance is refused. No core tool runs one of them.
//!
//! [`PERSON_ONLY`] adds the few commands the coverage cannot keep from MCP: one a tool covers by
//! asking the person, and the native folder dialogs, which the table files under `ui-only`.

use rb_commands::{CommandError, McpCoverage};

/// The classes of an `omitted` reason MCP still runs: the reason starts with one of them.
pub const RUNNABLE_CLASSES: &[&str] = &["ui-only", "display"];

/// Commands that are a person's whatever their coverage says, with the reason the refusal
/// names: `update.install` (its tool `update_install` shows the offer, only the person's click
/// installs, RB-090-14) and the project folder dialogs (RB-100-21).
pub const PERSON_ONLY: &[(&str, &str)] = &[
    (
        crate::updates::INSTALL_COMMAND,
        "a person's click; MCP asks with update_install",
    ),
    (
        crate::instance::open::OPEN,
        crate::instance::open::MCP_OMITTED,
    ),
    (
        crate::instance::open::NEW,
        crate::instance::open::MCP_OMITTED,
    ),
];

/// Whether MCP may run, and rebind, a command with `coverage`: one an MCP tool covers, or one
/// omitted with a reason of a [`RUNNABLE_CLASSES`] class.
#[must_use]
pub fn runnable(coverage: &McpCoverage) -> bool {
    match coverage {
        McpCoverage::Covered(_) => true,
        McpCoverage::Omitted(reason) => RUNNABLE_CLASSES
            .iter()
            .any(|class| reason.starts_with(class)),
    }
}

/// The check before MCP runs the command `id` of coverage `coverage`.
///
/// # Errors
///
/// [`CommandError::Failed`] naming the command and the reason: the registry's `omitted` reason,
/// or the one of [`PERSON_ONLY`].
pub fn check(id: &str, coverage: &McpCoverage) -> Result<(), CommandError> {
    if let Some((_, reason)) = PERSON_ONLY.iter().find(|(own, _)| *own == id) {
        return Err(refused(id, reason));
    }
    match coverage {
        McpCoverage::Omitted(reason) if !runnable(coverage) => Err(refused(id, reason)),
        _ => Ok(()),
    }
}

/// What every refusal says between the command and its reason.
pub const REFUSED: &str = "is a person's, MCP cannot run it";

fn refused(id: &str, reason: &str) -> CommandError {
    CommandError::Failed(format!("{id} {REFUSED}: {reason}"))
}

#[cfg(test)]
#[path = "refusal_tests.rs"]
mod tests;
