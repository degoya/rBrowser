//! Keys in flight (RB-100-18, S13): which views a key sent over CDP may be reaching right now,
//! so `OnPreKeyEvent` hands such a key to the page only and never to rBrowser's shortcuts.
//!
//! Every CDP message to the browser - the core's own (MCP `press_key`, the sync replay, the
//! recorder's playback, plugins), the CDP proxy's relay of a client and the DevTools endpoint's -
//! goes through [`super::CdpRouter::call`]. The router marks an `Input.dispatchKeyEvent` before
//! it writes it ([`KeyMarks::begin`]) and the mark ends when the call does: with the answer, the
//! router's timeout (a lost answer), the closed connection or a cancelled call. Chromium answers
//! the command only after the browser's keyboard path ran (`InputInjector::InjectKeyboardEvent`:
//! `RenderWidgetHostImpl::ForwardKeyboardEventWithCommands` calls the delegate's
//! `PreHandleKeyboardEvent` - CEF's `OnPreKeyEvent` - before it queues the event, and the answer
//! waits for that), so the key handler runs inside the mark.
//!
//! A mark belongs to the call's flat session; the session's target is learnt from the attaches
//! the router sees (`Target.attachToTarget`'s answer, `Target.attachedToTarget`). A key whose
//! session is no grid view's page - unknown, the browser target, a frame or a worker - marks
//! every view while it is out.

use std::collections::HashMap;
use std::sync::Mutex;

use rb_util::lock;
use serde_json::Value;

/// The methods whose key passes the browser's keyboard path. `Input.insertText` and
/// `Input.imeSetComposition` commit text to the renderer (`ImeCommitText`,
/// `ImeSetComposition`) and never reach `OnPreKeyEvent`.
const KEY_METHODS: &[&str] = &["Input.dispatchKeyEvent"];

/// Whether `method` sends a key through the browser's keyboard path.
pub(super) fn is_key_method(method: &str) -> bool {
    KEY_METHODS.contains(&method)
}

/// The keys in flight and the targets of the sessions they went to.
#[derive(Debug, Default)]
pub struct KeyMarks {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    /// A key call's id and its session (`None`: the browser target).
    in_flight: HashMap<u64, Option<String>>,
    /// A flat session and its target.
    targets: HashMap<String, String>,
}

impl KeyMarks {
    /// Marks the key call `id` to `session` until the returned mark is dropped.
    pub(super) fn begin(&self, id: u64, session: Option<&str>) -> KeyMark<'_> {
        lock(&self.inner)
            .in_flight
            .insert(id, session.map(str::to_owned));
        KeyMark { marks: self, id }
    }

    /// `session` is attached to `target`.
    pub(super) fn attached(&self, session: &str, target: &str) {
        lock(&self.inner)
            .targets
            .insert(session.to_owned(), target.to_owned());
    }

    /// Takes what an event tells of sessions: `Target.attachedToTarget` places one,
    /// `Target.detachedFromTarget` forgets it.
    pub(super) fn observe(&self, method: &str, params: &Value) {
        let session = params.get("sessionId").and_then(Value::as_str);
        match (method, session) {
            ("Target.attachedToTarget", Some(session)) => {
                if let Some(target) = params
                    .get("targetInfo")
                    .and_then(|info| info.get("targetId"))
                    .and_then(Value::as_str)
                {
                    self.attached(session, target);
                }
            }
            ("Target.detachedFromTarget", Some(session)) => {
                lock(&self.inner).targets.remove(session);
            }
            _ => {}
        }
    }

    /// The connection is gone, and every session with it.
    pub(super) fn forget_sessions(&self) {
        lock(&self.inner).targets.clear();
    }

    /// Whether no key is in flight.
    pub fn is_idle(&self) -> bool {
        lock(&self.inner).in_flight.is_empty()
    }

    /// Whether a key in flight may reach the view whose page is `target` (`None`: not attached
    /// yet); `views` are the page targets of every view. A key to another view's page leaves it
    /// alone; one that cannot be placed on a view marks it.
    pub fn marks_view(&self, target: Option<&str>, views: &[String]) -> bool {
        let inner = lock(&self.inner);
        inner.in_flight.values().any(|session| {
            match session
                .as_deref()
                .and_then(|session| inner.targets.get(session))
            {
                Some(held) => {
                    Some(held.as_str()) == target || !views.iter().any(|view| view == held)
                }
                None => true,
            }
        })
    }
}

/// A key in flight; dropping it ends the mark.
#[derive(Debug)]
pub(super) struct KeyMark<'a> {
    marks: &'a KeyMarks,
    id: u64,
}

impl Drop for KeyMark<'_> {
    fn drop(&mut self) {
        lock(&self.marks.inner).in_flight.remove(&self.id);
    }
}

#[cfg(test)]
#[path = "key_marks_tests.rs"]
mod tests;
