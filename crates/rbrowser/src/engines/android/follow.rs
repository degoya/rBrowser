//! An Android view follows the navigations of its cell (RB-095-02), as a WebKit window does
//! (`super::super::webkit::follow`, the one generic follower, RB-100-51): the Chromium stand-in
//! in the cell takes every navigation the sync, the address bar or MCP makes, and each one the
//! device's tab is not at already is loaded on the device too.

use std::sync::Arc;

use rb_engine::ViewId;

use super::engine::AndroidEngine;
use super::view::AndroidView;
use crate::engines::webkit::follow::Followed;
pub(super) use crate::engines::webkit::follow::watch;

impl Followed for AndroidEngine {
    type View = AndroidView;
    const VIEW: &'static str = "the Android view";

    fn followed(&self, view: ViewId) -> Option<Arc<AndroidView>> {
        self.view(view)
    }

    fn shown(view: &AndroidView) -> String {
        view.url()
    }
}
