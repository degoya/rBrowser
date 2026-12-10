//! Where a Firefox window is (RB-100-63): read back over `browser.getClientWindows`, as placed
//! or as the person left it; a window that is not a normal one has no rectangle to keep.

use rb_engine::external::WindowRect;
use rb_engine::test_support::conformance::sample_spec;
use rb_engine::{Engine, EngineKind, ViewId};

use crate::firefox::test_util::engine;
use crate::testing::FakeFirefox;

#[tokio::test]
async fn a_window_says_where_it_is() {
    let fake = FakeFirefox::start().await;
    let engine = engine(&fake, "");
    let view = engine
        .create_view(&sample_spec(EngineKind::Firefox, 3))
        .await
        .expect("view");
    let placed = WindowRect {
        x: 1200,
        y: 30,
        width: 400,
        height: 880,
    };
    view.set_window(placed).await.expect("placed");
    assert_eq!(view.window_rect().await.expect("read"), Some(placed));

    let context = engine.view_state(ViewId(3)).expect("state").context.clone();
    let window = format!("window-{context}");
    fake.place_window(&window, "normal", (-1500, 60, 500, 900));
    assert_eq!(
        view.window_rect().await.expect("read"),
        Some(WindowRect {
            x: -1500,
            y: 60,
            width: 500,
            height: 900,
        })
    );
    fake.place_window(&window, "minimized", (-32000, -32000, 160, 28));
    assert_eq!(view.window_rect().await.expect("read"), None);
    assert_eq!(fake.calls("browser.getClientWindows").len(), 3);
}
