//! Where a Safari window is (RB-100-63): read back with `GET /window/rect`, never at the cost
//! of the view's turn - a view busy with a replayed event is skipped this round.

use std::sync::Arc;

use rb_engine::external::WindowRect;
use rb_engine::test_support::conformance::sample_spec;
use rb_engine::{Engine, EngineKind, ViewId};

use crate::driver::Attached;
use crate::engine::SafariEngine;
use crate::testing::{CHROME, FakeSafari};

#[tokio::test]
async fn a_window_says_where_it_is_unless_its_view_is_busy() {
    let fake = FakeSafari::start().await;
    let engine = SafariEngine::new(Arc::new(Attached(fake.port())), "");
    let handle = engine
        .create_view(&sample_spec(EngineKind::Safari, 7))
        .await
        .expect("a view");
    let height = u32::try_from(844 + CHROME.1).expect("a height");
    assert_eq!(
        handle.window_rect().await.expect("read"),
        Some(WindowRect {
            x: 10,
            y: 20,
            width: 390,
            height,
        })
    );
    let view = engine.view(ViewId(7)).expect("the Safari view");
    let reads = fake.requests_to("/window/rect").len();
    let turn = view.turn().await.expect("the view's turn");
    assert_eq!(handle.window_rect().await.expect("skipped"), None);
    assert_eq!(
        fake.requests_to("/window/rect").len(),
        reads,
        "the driver was not asked"
    );
    drop(turn);
}
