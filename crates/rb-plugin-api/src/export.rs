//! The native side of the `export-plugin` world: `interface exporter` (`export` is a WIT keyword).
//!
//! An export plugin turns a recording (the recorder's JSON, RB-050-02) into code - Playwright
//! first. It answers text; the host writes it where the person chooses.

use crate::{ExportFormat, ExportOutput, Failure, PluginHost};

/// The most bytes one rendered file may have.
pub const MAX_EXPORT_BYTES: usize = 8 * 1024 * 1024;

/// The logic of an export plugin. A store lives for one call.
pub trait Exporter {
    /// The formats it writes.
    fn formats(&self) -> Vec<ExportFormat>;

    /// Renders `recording` (JSON) in `format`.
    ///
    /// # Errors
    ///
    /// The format is unknown or the recording does not fit it.
    fn render(
        &mut self,
        host: &mut dyn PluginHost,
        format: &str,
        recording: &str,
    ) -> Result<ExportOutput, Failure>;
}

/// Whether `name` is a file name an export may answer: one segment of `[A-Za-z0-9._-]`, nothing
/// Windows would change - the one rule of `rb_util::win_name` (RB-100-37), which the recorder's
/// export folder holds as well.
pub use rb_util::win_name::valid_file_name;

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
