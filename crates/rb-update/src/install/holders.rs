//! What still runs from the program folder (RB-099-32). A running program and the DLLs it
//! loaded cannot be replaced on Windows; the updater waits for every window ([`super::locks`]),
//! but an MCP bridge (`rbrowser mcp`, kept by an MCP client such as Claude Code for its whole
//! session) or a CEF child left behind hold no instance lock. When the old window does not end
//! or the switch fails, the failure names them, by role, id and program
//! ([`rb_process::own::describe`]), so a person knows what to close.

use std::path::Path;

use rb_process::OwnProcess;
use rb_process::own::describe_all;

/// What runs from `install` besides this process, for a failure's detail; `None` when nothing
/// does or the processes cannot be listed.
#[must_use]
pub fn named(install: &Path) -> Option<String> {
    let list = rb_process::processes_in(install).ok()?;
    summary(&list, install, std::process::id())
}

/// What of `list` runs from `install` besides `except`, as one sentence; `None` for nothing.
#[must_use]
pub fn summary(list: &[OwnProcess], install: &Path, except: u32) -> Option<String> {
    let holders = rb_process::own::holders(list, except);
    (!holders.is_empty()).then(|| {
        format!(
            "still running from the program folder: {}",
            describe_all(&holders, install)
        )
    })
}

/// `detail` with what holds the folder after it.
#[must_use]
pub fn with_holders(detail: String, holders: Option<String>) -> String {
    match holders {
        Some(holders) => format!("{detail}; {holders}"),
        None => detail,
    }
}

#[cfg(test)]
#[path = "holders_tests.rs"]
mod tests;
