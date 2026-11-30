//! The view of a full page put back when its capture is dropped mid-way (RB-099-41): a sitemap
//! shot over its deadline, an MCP client that gave up. The sections may have left the page's
//! fixed and sticky elements hidden and the page scrolled to its end; the guard shows them again
//! and scrolls the page back to where it was on the runtime, as `super::clean::around` undoes a
//! preparation. A capture that ends puts them back itself and disarms it.

use tokio::time::timeout;

use super::lazy::{CdpPage, LazyPage, Scroll, put_back};
use super::sections::SCRIPT_TIMEOUT;

/// Shows the hidden elements and scrolls the page back once dropped while armed.
pub(super) struct PutBackOnDrop {
    armed: Option<(CdpPage, Scroll)>,
}

impl PutBackOnDrop {
    /// Armed for `page`, which was at `start` before the capture.
    pub(super) fn new(page: CdpPage, start: Scroll) -> Self {
        Self {
            armed: Some((page, start)),
        }
    }

    /// The capture put the page back itself.
    pub(super) fn disarm(&mut self) {
        self.armed = None;
    }
}

impl Drop for PutBackOnDrop {
    fn drop(&mut self) {
        let Some((page, start)) = self.armed.take() else {
            return;
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => {
                runtime.spawn(async move { restore(&page, start).await });
            }
            Err(_) => tracing::warn!("a dropped full-page capture's page could not be put back"),
        }
    }
}

/// Shows what the sections hid on `page` and scrolls it back to `start`.
async fn restore(page: &dyn LazyPage, start: Scroll) {
    match timeout(SCRIPT_TIMEOUT, page.show_fixed()).await {
        Ok(Ok(shown)) => tracing::debug!(shown, "a dropped capture's hidden elements shown"),
        Ok(Err(error)) => tracing::warn!(%error, "a dropped capture's hidden elements stay"),
        Err(_) => tracing::warn!("a dropped capture's hidden elements were not shown in time"),
    }
    put_back(page, start).await;
}
