//! `mcp.stdioAutoStart` (RB-030-02) for `rbrowser mcp`: the logic is the bridge's
//! (`rb_mcp_bridge::autostart`, RB-099-40), shared with `rbrowser-mcp`; `rbrowser mcp` starts
//! this program. The tests are the bridge's.

use std::path::Path;

use rb_mcp::stdio::Locator;
pub use rb_mcp_bridge::autostart::{WAIT, arguments, wanted};

/// Starts this program for `root` and waits up to [`WAIT`] until `locator` finds its server.
/// Whether it was found; a failure is logged, the bridge answers as without an instance.
pub fn start_and_wait(root: &Path, locator: &Locator) -> bool {
    match rb_util::program::executable() {
        Ok(exe) => rb_mcp_bridge::autostart::start_and_wait(&exe, root, locator),
        Err(error) => {
            tracing::warn!(%error, "rbrowser mcp cannot start rBrowser: no program path");
            false
        }
    }
}
