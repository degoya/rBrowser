//! Whether a copy that was started directly - from a taskbar pin, the Dock, a shortcut - may run
//! on (RB-100-11). Such a start bypasses the installation's decision, so the copy checks what the
//! installation would: the setting still names the copy's distribution, the person's
//! confirmation still covers the runtime the copy was made of, and the installation's program
//! files are still those the copy took (no update since). Otherwise the installation starts in
//! the copy's stead and decides again. Pure over what the start read, tested everywhere.

use std::path::Path;

use super::confirm::{Confirmation, same_folder};
use super::sync::{Entry, SourceState, digest, stat};

/// Whether the copy made of `state` from the distribution `source` may run on for the setting's
/// value `setting`, the person's `confirmation` and the installation's program files `now`.
#[must_use]
pub fn is_current(
    setting: &str,
    source: &str,
    confirmation: Option<&Confirmation>,
    state: Option<&SourceState>,
    now: &[Entry],
) -> bool {
    let setting = setting.trim();
    let Some(state) = state else {
        return false;
    };
    !setting.is_empty()
        && same_folder(setting, source)
        && confirmation.is_some_and(|found| found.covers(setting, &digest(&state.runtime)))
        && super::sync::same_stats(&state.program, now)
}

/// The installation's program files as they are now, by the paths `state` recorded, below
/// `origin` (the installation's folder, or the folder of its bundle on macOS). A missing file
/// gets a length no file has, so it never matches.
#[must_use]
pub fn program_now(state: &SourceState, origin: &Path) -> Vec<Entry> {
    state
        .program
        .iter()
        .map(|entry| {
            let (len, mtime) = stat(&origin.join(&entry.path)).unwrap_or((u64::MAX, None));
            Entry {
                path: entry.path.clone(),
                len,
                mtime,
                sha256: String::new(),
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "in_copy_tests.rs"]
mod tests;
