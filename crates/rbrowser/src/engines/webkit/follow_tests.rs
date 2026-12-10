use std::sync::Arc;

use rb_engine::test_support::{FakeEngine, FakeView};
use rb_engine::{Emulation, Engine as _, EngineKind, ViewEvent, ViewId, ViewSpec};
use tokio::sync::broadcast;

use super::{Followed, follow, follows};

#[test]
fn a_window_follows_page_urls_it_is_not_at() {
    assert!(follows("http://localhost/", "http://localhost/about"));
    assert!(follows("", "https://example.test/"));
    assert!(follows("http://a/", "file:///C:/site/index.html"));
    assert!(!follows("http://localhost/about", "http://localhost/about"));
}

#[test]
fn internal_pages_are_never_followed() {
    assert!(!follows("http://a/", "about:blank#rb-view-3"));
    assert!(!follows("http://a/", "about:blank"));
    assert!(!follows("http://a/", "chrome://version"));
    assert!(!follows(
        "http://a/",
        "devtools://devtools/bundled/inspector.html"
    ));
}

/// The fake external engine follows by the one generic loop, as WebKit, Android and Safari do.
impl Followed for FakeEngine {
    type View = FakeView;
    const VIEW: &'static str = "the fake view";

    fn followed(&self, view: ViewId) -> Option<Arc<FakeView>> {
        self.view(view)
    }

    fn shown(view: &FakeView) -> String {
        view.url()
    }
}

/// A fake external engine with view `view` at `url`.
async fn engine_with(view: ViewId, url: &str) -> Arc<FakeEngine> {
    let engine = FakeEngine::new(EngineKind::Webkit);
    let breakpoint = crate::host::state::default_config().breakpoints[0].clone();
    engine
        .create_view(&ViewSpec {
            view: Some(view),
            breakpoint,
            emulation: Emulation::default(),
            url: url.to_owned(),
            title: String::new(),
            window: None,
            cell: None,
        })
        .await
        .expect("opens");
    engine
}

fn shown(engine: &FakeEngine, view: ViewId) -> String {
    engine.view(view).expect("the view").url()
}

/// The events are sent and the sender dropped before the loop runs: it reads what is left and
/// ends at `Closed`, no clock involved.
#[tokio::test]
async fn a_navigation_of_the_cell_is_followed_and_a_marker_is_not() {
    let engine = engine_with(ViewId(1), "http://a/old").await;
    let (events, receiver) = broadcast::channel(8);
    for url in ["about:blank#rb-view-1", "http://a/new"] {
        events
            .send(ViewEvent::Navigated {
                view: ViewId(1),
                url: url.to_owned(),
            })
            .expect("sent");
    }
    drop(events);
    follow(receiver, Arc::downgrade(&engine), Vec::new).await;
    assert_eq!(shown(&engine, ViewId(1)), "http://a/new");
}

/// RB-100-51: a follower that lagged behind - the `Navigated` was pushed out by later events -
/// takes every view to its cell's URL now.
#[tokio::test]
async fn a_lagged_follower_goes_to_the_cells_url_now() {
    let engine = engine_with(ViewId(1), "http://a/old").await;
    let (events, receiver) = broadcast::channel(1);
    events
        .send(ViewEvent::Navigated {
            view: ViewId(1),
            url: "http://a/new".to_owned(),
        })
        .expect("sent");
    events.send(ViewEvent::Updated(ViewId(1))).expect("sent");
    drop(events);
    let cells = || {
        vec![
            (ViewId(1), "http://a/new".to_owned()),
            // A cell without an external view is left alone.
            (ViewId(2), "http://a/other".to_owned()),
        ]
    };
    follow(receiver, Arc::downgrade(&engine), cells).await;
    assert_eq!(shown(&engine, ViewId(1)), "http://a/new");
    assert!(engine.view(ViewId(2)).is_none());
}
