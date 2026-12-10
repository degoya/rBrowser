//! The answer to `plugins.active.<id>` (RB-100-46): whether another plugin is active, for the
//! first-party plugins only - a plugin learns nothing about the plugins a person installed.

use super::super::first_party;

/// `"true"` when `other` is a first-party plugin the window's runtime serves (`served`) and the
/// person did not switch off (`disabled`, the user's `plugins.disabled`), `"false"` otherwise -
/// also without a window (`None`), where no plugin runs for the other to defer to. A first-party
/// plugin that is not installed (structured-data is not in the recommended set) is not active,
/// so its peer keeps reporting what only it would report.
pub fn active_answer<T: AsRef<str>>(other: &str, disabled: Option<&[T]>, served: bool) -> String {
    let active = served
        && disabled.is_some_and(|disabled| {
            first_party::is_first_party(other) && !disabled.iter().any(|id| id.as_ref() == other)
        });
    active.to_string()
}

#[cfg(test)]
#[path = "peers_tests.rs"]
mod tests;
