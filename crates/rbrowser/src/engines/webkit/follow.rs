//! A WebKit window follows the navigations of its cell (RB-040-04). Chromium shows each external
//! view's cell in the grid (RB-040-01), so every navigation the sync, the address bar or MCP
//! makes there - a host `Navigated` event of that view - is the URL the WebKit window loads too.
//! Reload, back and forward reach the window through the sync's replay of the keys and through
//! the navigations they cause.
//!
//! The follower is generic ([`Followed`], [`watch`]): Android's views, Safari's windows and iOS
//! views follow their cells by the same loop (RB-100-51). A receiver that lagged behind the
//! host's events may have missed a navigation, so every view then goes to its cell's URL now.

use std::sync::{Arc, Weak};

use rb_engine::{ViewEvent, ViewHandle, ViewHost, ViewId};
use tokio::runtime::Handle;
use tokio::sync::broadcast::{self, error::RecvError};

use super::engine::WebkitEngine;
use super::view::WebkitView;
use crate::host::Host;

/// Whether a WebKit view at `current` loads `url`: a page URL it is not at already. The cell's
/// marker URL (`about:blank#rb-view-<id>`) and other internal pages are never followed.
pub fn follows(current: &str, url: &str) -> bool {
    let page = ["http://", "https://", "file:"]
        .iter()
        .any(|scheme| url.starts_with(scheme));
    page && url != current
}

/// An external engine whose views follow their cells' navigations.
pub(crate) trait Followed: Send + Sync + 'static {
    /// One of its views.
    type View: ViewHandle + 'static;
    /// What the log calls one of its views: "the WebKit window".
    const VIEW: &'static str;
    /// Its view `view`, while it has one.
    fn followed(&self, view: ViewId) -> Option<Arc<Self::View>>;
    /// The URL `view` shows.
    fn shown(view: &Self::View) -> String;
}

impl Followed for WebkitEngine {
    type View = WebkitView;
    const VIEW: &'static str = "the WebKit window";

    fn followed(&self, view: ViewId) -> Option<Arc<WebkitView>> {
        self.view(view)
    }

    fn shown(view: &WebkitView) -> String {
        view.url()
    }
}

/// Follows `host`'s navigations into `engine`'s views, on `runtime`.
pub(crate) fn watch<E: Followed>(host: &Arc<Host>, engine: &Arc<E>, runtime: &Handle) {
    let events = host.subscribe();
    let host = Arc::downgrade(host);
    let cells = move || {
        host.upgrade()
            .map(|host| {
                host.views()
                    .into_iter()
                    .map(|info| (info.id, info.url))
                    .collect()
            })
            .unwrap_or_default()
    };
    runtime.spawn(follow(events, Arc::downgrade(engine), cells));
}

/// The follower's loop over `events` until they or `engine` end; `cells` answers every view's
/// cell URL now, for a receiver that lagged behind.
pub(crate) async fn follow<E: Followed>(
    mut events: broadcast::Receiver<ViewEvent>,
    engine: Weak<E>,
    cells: impl Fn() -> Vec<(ViewId, String)> + Send + 'static,
) {
    loop {
        let wanted = match events.recv().await {
            Ok(ViewEvent::Navigated { view, url }) => vec![(view, url)],
            Ok(_) => continue,
            // A missed `Navigated` left a view on its old URL: every one goes to its cell's.
            Err(RecvError::Lagged(_)) => cells(),
            Err(RecvError::Closed) => return,
        };
        let Some(engine) = engine.upgrade() else {
            return;
        };
        for (view, url) in wanted {
            let Some(handle) = engine.followed(view) else {
                continue;
            };
            if !follows(&E::shown(&handle), &url) {
                continue;
            }
            if let Err(error) = ViewHandle::navigate(handle.as_ref(), &url).await {
                tracing::debug!(%view, %error, "{} did not follow", E::VIEW);
            }
        }
    }
}

#[cfg(test)]
#[path = "follow_tests.rs"]
mod tests;
