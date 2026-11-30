//! A browser end for the capture tests: answers each method from a script (a result or a CDP
//! error; one for a session first; a function of the message; a turn of results, the last kept),
//! `{}` for the rest, and records every message in order.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};

use rb_engine::EngineError;
use serde_json::{Value, json};

use crate::cdp::{CdpRouter, CdpTransport, lock};

#[derive(Default)]
pub(crate) struct Scripted {
    router: Mutex<Weak<CdpRouter>>,
    answers: Mutex<HashMap<String, Result<Value, String>>>,
    /// Answers in one session (method, session), before the method's own.
    in_session: Mutex<HashMap<(String, String), Result<Value, String>>>,
    sent: Mutex<Vec<Value>>,
    /// Results given in turn, before the method's own; the last one stays.
    in_turn: Mutex<HashMap<String, VecDeque<Value>>>,
    /// Answers computed from the message, before a turn (a page that scrolls, RB-099-41).
    computed: Mutex<HashMap<String, Arc<Computed>>>,
    /// Methods that go unanswered from their n-th call on (counted from 0), and the calls so far.
    stalled: Mutex<HashMap<String, (usize, usize)>>,
}

/// An answer computed from the message sent: a result or a CDP error.
type Computed = dyn Fn(&Value) -> Result<Value, String> + Send + Sync;

impl Scripted {
    pub(crate) fn connect() -> (Arc<Self>, Arc<CdpRouter>) {
        let script = Arc::new(Self::default());
        let router = CdpRouter::new(script.clone());
        *lock(&script.router) = Arc::downgrade(&router);
        (script, router)
    }

    pub(crate) fn answer(&self, method: &str, result: Value) {
        lock(&self.answers).insert(method.to_owned(), Ok(result));
    }

    /// Answers `method` with `results` one after another, the last for every call after it.
    pub(crate) fn answer_in_turn(&self, method: &str, results: Vec<Value>) {
        lock(&self.in_turn).insert(method.to_owned(), results.into());
    }

    /// Answers `method` with what `answer` makes of each message (its `params`, `sessionId`).
    pub(crate) fn answer_with(
        &self,
        method: &str,
        answer: impl Fn(&Value) -> Result<Value, String> + Send + Sync + 'static,
    ) {
        lock(&self.computed).insert(method.to_owned(), Arc::new(answer));
    }

    /// Leaves `method` unanswered from its `nth` call on (counted from 0): a browser that hangs.
    pub(crate) fn stall_from(&self, method: &str, nth: usize) {
        lock(&self.stalled).insert(method.to_owned(), (nth, 0));
    }

    pub(crate) fn fail(&self, method: &str, message: &str) {
        lock(&self.answers).insert(method.to_owned(), Err(message.to_owned()));
    }

    /// Fails `method` in `session` only.
    pub(crate) fn fail_in(&self, method: &str, session: &str, message: &str) {
        lock(&self.in_session).insert(
            (method.to_owned(), session.to_owned()),
            Err(message.to_owned()),
        );
    }

    /// The methods sent, in order.
    pub(crate) fn methods(&self) -> Vec<String> {
        lock(&self.sent)
            .iter()
            .filter_map(|message| message["method"].as_str().map(str::to_owned))
            .collect()
    }

    /// Every message sent, in order.
    pub(crate) fn sent(&self) -> Vec<Value> {
        lock(&self.sent).clone()
    }

    /// The parameters of every message sent with `method`, in order.
    pub(crate) fn params(&self, method: &str) -> Vec<Value> {
        lock(&self.sent)
            .iter()
            .filter(|message| message["method"] == method)
            .map(|message| message["params"].clone())
            .collect()
    }

    /// Delivers an event as the browser would.
    pub(crate) fn emit(&self, message: Value) {
        if let Some(router) = lock(&self.router).upgrade() {
            router.on_message(message);
        }
    }
}

impl Scripted {
    /// The next result of `method`'s turn; the last one stays.
    fn turn(&self, method: &str) -> Option<Value> {
        lock(&self.in_turn).get_mut(method).and_then(|results| {
            if results.len() > 1 {
                results.pop_front()
            } else {
                results.front().cloned()
            }
        })
    }
}

impl CdpTransport for Scripted {
    fn send(&self, frame: Vec<u8>) -> Result<(), EngineError> {
        let body = frame.strip_suffix(&[0]).unwrap_or(&frame);
        let message: Value = serde_json::from_slice(body)
            .map_err(|error| EngineError::Invalid(error.to_string()))?;
        lock(&self.sent).push(message.clone());
        let method = message["method"].as_str().unwrap_or_default();
        let session = message["sessionId"].as_str().unwrap_or_default();
        let key = (method.to_owned(), session.to_owned());
        let stalled = lock(&self.stalled)
            .get_mut(method)
            .is_some_and(|(nth, calls)| {
                *calls += 1;
                *calls > *nth
            });
        if stalled {
            return Ok(());
        }
        // Each taken out of its lock first: a function may read the script.
        let in_session = lock(&self.in_session).get(&key).cloned();
        let computed = lock(&self.computed).get(method).cloned();
        let scripted = match (in_session, computed) {
            (Some(answer), _) => Some(answer),
            (None, Some(answer)) => Some(answer(&message)),
            // A turn is taken only when nothing before it answered.
            (None, None) => self
                .turn(method)
                .map(Ok)
                .or_else(|| lock(&self.answers).get(method).cloned()),
        };
        let reply = match scripted.as_ref() {
            Some(Ok(result)) => json!({ "id": message["id"], "result": result }),
            Some(Err(text)) => {
                json!({ "id": message["id"], "error": { "code": -32000, "message": text } })
            }
            None => json!({ "id": message["id"], "result": {} }),
        };
        if let Some(router) = lock(&self.router).upgrade() {
            router.on_message(reply);
        }
        Ok(())
    }
}
