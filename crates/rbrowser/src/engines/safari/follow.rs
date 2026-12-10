//! A Safari window - and an iOS view (RB-095-04) - follows the navigations of its cell
//! (RB-095-03), as WebKit's does (`super::super::webkit::follow`, the one generic follower,
//! RB-100-51): every navigation the sync, the address bar or MCP makes in the cell's Chromium
//! stand-in is the URL the Safari window loads too, unless it is there already or the URL is no
//! page (the cell's marker, internal pages).

use std::sync::Arc;

use rb_engine::ViewId;
use rb_safari::SafariEngine;
use rb_safari::view::SafariView;

use crate::engines::webkit::follow::Followed;
pub(in crate::engines) use crate::engines::webkit::follow::watch;

impl Followed for SafariEngine {
    type View = SafariView;
    const VIEW: &'static str = "the Safari window";

    fn followed(&self, view: ViewId) -> Option<Arc<SafariView>> {
        self.view(view)
    }

    fn shown(view: &SafariView) -> String {
        view.url()
    }
}
