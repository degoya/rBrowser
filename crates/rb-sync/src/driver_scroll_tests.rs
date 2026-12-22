//! A view behind and the scrolls waiting for it (RB-090-33). The fixture is `driver_tests`.

use super::*;
use crate::event::ScrollData;

fn scroll(seq: u64, y: f64, container: Option<&str>) -> EventMessage {
    message(
        seq,
        SyncEvent::Scroll(ScrollData {
            container: container.map(target),
            anchor: None,
            x: 0.0,
            y,
            max_x: 0.0,
            max_y: 5000.0,
        }),
    )
}

/// A replay whose calls wait until the test opens the gate, so a view's queue fills behind the
/// first one.
#[derive(Default)]
struct Gated {
    calls: Mutex<Vec<ReplayRequest>>,
    open: std::sync::atomic::AtomicBool,
    gate: tokio::sync::Notify,
}

impl Gated {
    fn open(&self) {
        self.open.store(true, Ordering::SeqCst);
        self.gate.notify_waiters();
    }

    /// What `view` replayed, in order: `click`, `scroll <y>`, `scroll aside <y>`.
    fn replayed(&self, view: ViewId) -> Vec<String> {
        lock(&self.calls)
            .iter()
            .filter(|request| request.target == view)
            .map(|request| match &*request.event {
                SyncEvent::Click(_) => "click".to_owned(),
                SyncEvent::Scroll(data) if data.container.is_some() => {
                    format!("scroll aside {}", data.y)
                }
                SyncEvent::Scroll(data) => format!("scroll {}", data.y),
                _ => "other".to_owned(),
            })
            .collect()
    }
}

#[async_trait::async_trait]
impl Replay for Gated {
    async fn dispatch(&self, request: ReplayRequest) -> ReplayOutcome {
        lock(&self.calls).push(request);
        let opened = self.gate.notified();
        if !self.open.load(Ordering::SeqCst) {
            opened.await;
        }
        ReplayOutcome::Done
    }
}

/// RB-090-33: a view behind replays only the last of the scrolls queued one after the other -
/// a click between them separates them, and another scroller's scroll is its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_view_behind_replays_only_the_last_of_consecutive_scrolls() {
    let setup = setup(Duration::from_secs(30));
    let gated = Arc::new(Gated::default());
    setup.hub.set_replay(gated.clone());
    setup.hub.on_event(A, &click(1, "button"));
    within(Duration::from_secs(1), || gated.replayed(B).len() == 1).await;
    for seq in 2..=11 {
        setup.hub.on_event(A, &scroll(seq, seq as f64 * 10.0, None));
    }
    setup.hub.on_event(A, &click(12, "a"));
    for seq in 13..=22 {
        setup.hub.on_event(A, &scroll(seq, seq as f64 * 10.0, None));
    }
    setup.hub.on_event(A, &scroll(23, 5.0, Some("aside")));
    gated.open();
    within(Duration::from_secs(1), || {
        gated
            .replayed(B)
            .last()
            .is_some_and(|last| last.starts_with("scroll aside"))
    })
    .await;
    assert_eq!(
        gated.replayed(B),
        [
            "click",
            "scroll 110",
            "click",
            "scroll 220",
            "scroll aside 5"
        ]
    );
}

fn queued(event: &EventMessage, epoch: u64) -> Queued {
    Queued {
        request: ReplayRequest {
            source: A,
            target: B,
            top: event.top,
            frame: event.frame.clone().map(Arc::from),
            event: Arc::new(event.event.clone()),
            block_submit: false,
        },
        epoch,
        routed: Instant::now(),
    }
}

#[test]
fn only_a_scroll_of_the_same_scroller_and_document_supersedes_a_scroll() {
    let first = queued(&scroll(1, 10.0, None), 0);
    assert!(supersedes(&first, &queued(&scroll(2, 20.0, None), 0)));
    // Another document, another scroller, an iframe's scroll, a click: each is replayed.
    assert!(!supersedes(&first, &queued(&scroll(2, 20.0, None), 1)));
    assert!(!supersedes(
        &first,
        &queued(&scroll(2, 20.0, Some("aside")), 0)
    ));
    let mut framed = scroll(2, 20.0, None);
    framed.frame = Some(vec!["iframe#pay".to_owned()]);
    assert!(!supersedes(&first, &queued(&framed, 0)));
    assert!(!supersedes(&first, &queued(&click(2, "a"), 0)));
    assert!(!supersedes(
        &queued(&click(1, "a"), 0),
        &queued(&click(2, "a"), 0)
    ));
}
