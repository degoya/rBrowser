//! The requests that wait for one of the bridge's workers (RB-100-72). [`MAX_CALLS`] run at once;
//! up to [`MAX_WAITING`] more wait here in the client's order, then the bridge reads no further.
//! One the client cancels while it waits is taken out and never runs.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

use rb_util::{condvar_wait, lock};
use serde_json::Value;

use super::Message;

/// The most requests forwarded at once.
pub(super) const MAX_CALLS: usize = 8;
/// The most requests that wait for a worker.
const MAX_WAITING: usize = 256;

/// The queue between the reader of stdin and the workers.
#[derive(Default)]
pub(super) struct Calls {
    queue: Mutex<Queue>,
    /// The queue changed: a call came or went, or no more come.
    changed: Condvar,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Message>,
    closed: bool,
}

impl Calls {
    /// Queues `call`; blocks while [`MAX_WAITING`] wait.
    pub(super) fn push(&self, call: Message) {
        let mut queue = lock(&self.queue);
        while queue.waiting.len() >= MAX_WAITING {
            queue = condvar_wait(&self.changed, queue);
        }
        queue.waiting.push_back(call);
        drop(queue);
        self.changed.notify_all();
    }

    /// The next call; `None` once the queue is closed and empty.
    pub(super) fn take(&self) -> Option<Message> {
        let mut queue = lock(&self.queue);
        loop {
            if let Some(call) = queue.waiting.pop_front() {
                drop(queue);
                self.changed.notify_all();
                return Some(call);
            }
            if queue.closed {
                return None;
            }
            queue = condvar_wait(&self.changed, queue);
        }
    }

    /// Takes out the waiting call with `id`; `false` when none waits (it runs or is done).
    pub(super) fn cancel(&self, id: &Value) -> bool {
        let mut queue = lock(&self.queue);
        let before = queue.waiting.len();
        queue.waiting.retain(|call| call.id.as_ref() != Some(id));
        queue.waiting.len() < before
    }

    /// No more calls come: the workers finish what waits and end.
    pub(super) fn close(&self) {
        lock(&self.queue).closed = true;
        self.changed.notify_all();
    }

    /// Drops what waits: nobody reads the answers any more.
    pub(super) fn abandon(&self) {
        lock(&self.queue).waiting.clear();
        self.changed.notify_all();
    }
}
