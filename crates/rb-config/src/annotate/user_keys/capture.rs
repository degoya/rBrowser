//! The user settings keys of the Capture category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, protected};

/// The Capture category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    // Video (RB-080-02): the path names a program rBrowser runs - never over MCP.
    protected("tools.ffmpegPath", Category::Capture, "video"),
    // Where a sitemap capture's gallery opens (RB-090-83): the person's, and no MCP caller's -
    // `system` hands a file of the repository to the system browser.
    protected("sitemap.galleryOpensIn", Category::Capture, "sitemap"),
    // Where a bug report goes and the look at its texts first (RB-093-04): the person's, and no
    // MCP caller's - a report holds the page's state, and the preview is a privacy condition.
    protected("report.folder", Category::Capture, "report"),
    protected("report.preview", Category::Capture, "report"),
];
