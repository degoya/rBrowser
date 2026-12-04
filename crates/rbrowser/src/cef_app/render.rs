//! The renderer side: `window.cefQuery` exists only in the shell's own pages
//! (`rbrowser://ui/`); the pages under test never see it. A plugin panel's frame, and every
//! frame below it, loses the WebRTC constructors before its first script runs (RB-100-17,
//! `panels::WEBRTC_GLOBALS`): its CSP has no say over ICE candidates.

use std::os::raw::c_int;
use std::sync::{Arc, OnceLock};

use cef::wrapper::message_router::{
    MessageRouterConfig, MessageRouterRendererSide, MessageRouterRendererSideHandlerCallbacks,
    RendererSideRouter,
};
use cef::*;

use crate::plugins::panels;
use crate::shell::is_shell_url;

/// The most ancestors [`frame_urls`] climbs; a page nests far fewer frames.
const MAX_DEPTH: usize = 64;

static ROUTER: OnceLock<Arc<RendererSideRouter>> = OnceLock::new();

fn router() -> &'static Arc<RendererSideRouter> {
    ROUTER.get_or_init(|| RendererSideRouter::new(MessageRouterConfig::default()))
}

fn is_shell_frame(frame: &Frame) -> bool {
    frame.is_main() != 0 && is_shell_url(&CefString::from(&frame.url()).to_string())
}

/// The URL of `frame`, then each ancestor's (in the renderer, the ancestors this process holds;
/// in the browser, all of them).
pub(super) fn frame_urls(frame: &Frame) -> Vec<String> {
    let mut urls = vec![CefString::from(&frame.url()).to_string()];
    let mut parent = frame.parent();
    while let Some(next) = parent {
        if urls.len() > MAX_DEPTH {
            break;
        }
        urls.push(CefString::from(&next.url()).to_string());
        parent = next.parent();
    }
    urls
}

/// A panel's script context without the WebRTC constructors (RB-100-17).
fn strip_webrtc(context: &V8Context) {
    let Some(global) = context.global() else {
        return;
    };
    for name in panels::WEBRTC_GLOBALS {
        // Absent (a build without the interface) is as good as deleted.
        global.delete_value_bykey(Some(&CefString::from(name)));
    }
}

wrap_render_process_handler! {
    pub struct ShellRenderer {}

    impl RenderProcessHandler {
        fn on_context_created(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let Some(frame) = frame else {
                return;
            };
            if let Some(context) = context.as_deref()
                && panels::in_panel(frame_urls(frame).iter().map(String::as_str))
            {
                strip_webrtc(context);
            }
            if is_shell_frame(frame) {
                router().on_context_created(
                    browser.map(|browser| browser.clone()),
                    Some(frame.clone()),
                    context.map(|context| context.clone()),
                );
            }
        }

        fn on_context_released(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let Some(frame) = frame else {
                return;
            };
            if is_shell_frame(frame) {
                router().on_context_released(
                    browser.map(|browser| browser.clone()),
                    Some(frame.clone()),
                    context.map(|context| context.clone()),
                );
            }
        }

        fn on_process_message_received(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            source_process: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> c_int {
            c_int::from(router().on_process_message_received(
                browser.map(|browser| browser.clone()),
                frame.map(|frame| frame.clone()),
                Some(source_process),
                message.map(|message| message.clone()),
            ))
        }
    }
}
