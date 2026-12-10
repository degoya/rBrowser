//! Where the person left an external window (RB-100-63): a change between two looks at a window
//! the app did not place meanwhile is the person's move - it becomes the view's window and its
//! engine's and breakpoint's remembered one, and `remember` opens it there again, in this run
//! and the next. Where the engine put a window the app placed, a window in its cell and one
//! covering a monitor are not the person's choice. The fixture is `manager_tests`.

use std::collections::BTreeMap;
use std::sync::Arc;

use rb_config::EngineKind;

use super::super::tests::{screen, setup, status, until};
use super::remember_key;
use crate::ViewId;
use crate::external::{ExternalStatus, ExternalWindows, Placement, WindowRect};
use crate::test_support::FakeView;
use crate::test_support::conformance::sample_spec;

const MOVED: WindowRect = WindowRect {
    x: 2100,
    y: 140,
    width: 500,
    height: 900,
};

fn none(_: ViewId) -> bool {
    false
}

/// Looks until the window `fake` reports has been seen twice alike: the app's placement is the
/// baseline from then on.
async fn settle(windows: &ExternalWindows) {
    assert!(windows.poll_windows(none).await.is_empty(), "first look");
    assert!(windows.poll_windows(none).await.is_empty(), "second look");
}

async fn running(windows: &ExternalWindows, views: &[u32]) {
    until(|| {
        views
            .iter()
            .all(|view| status(windows, *view) == Some(ExternalStatus::Running))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_window_reopens_where_the_person_left_it() {
    let setup = setup(true);
    setup.windows.set_screen(screen());
    setup.windows.set_placement(Placement::Remember);
    let mut spec = sample_spec(EngineKind::Firefox, 4);
    spec.window = None;
    let key = remember_key(EngineKind::Firefox, &spec.breakpoint.id);
    assert_eq!(key, "firefox:firefox-phone");
    setup.windows.sync(vec![spec.clone()]);
    running(&setup.windows, &[4]).await;
    let first = setup.firefox.view(ViewId(4)).expect("opened");
    assert_ne!(first.window(), Some(MOVED));
    settle(&setup.windows).await;

    first.move_by_hand(MOVED);
    let moved = setup.windows.poll_windows(none).await;
    assert_eq!(moved, vec![(key.clone(), MOVED)]);
    assert_eq!(
        setup.windows.view(ViewId(4)).and_then(|known| known.window),
        Some(MOVED)
    );
    assert!(setup.windows.poll_windows(none).await.is_empty(), "no move");

    // Closed by hand and opened again: where it was left.
    first.close_by_user();
    until(|| status(&setup.windows, 4) == Some(ExternalStatus::Closed)).await;
    setup
        .windows
        .restart(EngineKind::Firefox, Some(ViewId(4)))
        .expect("restarts");
    until(|| setup.firefox.views().len() == 2).await;
    let second = setup.firefox.views().pop().expect("the new window");
    assert_eq!(second.window(), Some(MOVED));

    // The next run of the app: the kept rectangles are all it knows.
    let next = super::super::tests::setup(true);
    next.windows.set_screen(screen());
    next.windows.set_placement(Placement::Remember);
    next.windows.set_remembered(BTreeMap::from_iter(moved));
    next.windows.sync(vec![spec]);
    running(&next.windows, &[4]).await;
    assert_eq!(
        next.firefox.view(ViewId(4)).and_then(|fake| fake.window()),
        Some(MOVED)
    );
}

/// Safari moves only the corner, Firefox clamps to its smallest size and the work area, the
/// app moves a window out of its cell: none of that is the person's move.
#[tokio::test(flavor = "multi_thread")]
async fn what_the_app_or_the_engine_placed_is_not_a_choice() {
    let setup = setup(true);
    setup.windows.set_screen(screen());
    setup
        .windows
        .sync(vec![sample_spec(EngineKind::Firefox, 4)]);
    running(&setup.windows, &[4]).await;
    let fake = setup.firefox.view(ViewId(4)).expect("opened");
    // The engine put the window elsewhere than asked.
    let clamped = WindowRect {
        x: 10,
        y: 20,
        width: 450,
        height: 844,
    };
    fake.move_by_hand(clamped);
    settle(&setup.windows).await;
    assert_ne!(
        setup.windows.view(ViewId(4)).and_then(|known| known.window),
        Some(clamped),
        "not taken"
    );

    // Arranged by the app: the new place is the baseline, not a move.
    assert_eq!(setup.windows.arrange(), [ViewId(4)]);
    until(|| fake.window() != Some(clamped)).await;
    settle(&setup.windows).await;

    // In its cell the window follows the cell; released, the app moves it out.
    assert!(setup.windows.set_embedded(ViewId(4), true));
    fake.move_by_hand(MOVED);
    assert!(
        setup.windows.poll_windows(none).await.is_empty(),
        "in its cell"
    );
    assert!(setup.windows.set_embedded(ViewId(4), false));
    fake.move_by_hand(clamped);
    settle(&setup.windows).await;

    // Asked into its cell (the app's word, not yet bound): left alone.
    fake.move_by_hand(MOVED);
    let asked_in = |view: ViewId| view == ViewId(4);
    assert!(setup.windows.poll_windows(asked_in).await.is_empty());
    // A placement by the app meanwhile: the next look is a baseline again.
    setup.windows.placed_by_app(ViewId(4));
    settle(&setup.windows).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_window_covering_a_monitor_is_not_kept() {
    let setup = setup(true);
    setup.windows.set_screen(screen());
    setup
        .windows
        .sync(vec![sample_spec(EngineKind::Firefox, 4)]);
    running(&setup.windows, &[4]).await;
    settle(&setup.windows).await;
    let fake = setup.firefox.view(ViewId(4)).expect("opened");
    // Full screen or maximised: the whole work area, or more.
    let full = screen().monitors[0];
    fake.move_by_hand(full);
    assert!(setup.windows.poll_windows(none).await.is_empty());
    fake.move_by_hand(WindowRect {
        x: full.x - 8,
        y: full.y - 8,
        width: full.width + 16,
        height: full.height + 16,
    });
    assert!(setup.windows.poll_windows(none).await.is_empty());
    assert_ne!(
        setup.windows.view(ViewId(4)).and_then(|known| known.window),
        Some(full)
    );
}

/// A hung engine holds no other window's look: each read has its own short deadline.
#[tokio::test(start_paused = true)]
async fn a_window_that_does_not_answer_holds_up_no_other() {
    let setup = setup(true);
    setup.windows.set_screen(screen());
    setup.windows.sync(vec![
        sample_spec(EngineKind::Firefox, 4),
        sample_spec(EngineKind::Firefox, 6),
    ]);
    running(&setup.windows, &[4, 6]).await;
    settle(&setup.windows).await;
    let stalled: Arc<FakeView> = setup.firefox.view(ViewId(4)).expect("view 4");
    stalled.stall_window();
    setup
        .firefox
        .view(ViewId(6))
        .expect("view 6")
        .move_by_hand(MOVED);
    let moved = setup.windows.poll_windows(none).await;
    assert_eq!(
        moved,
        vec![(remember_key(EngineKind::Firefox, "firefox-phone"), MOVED)]
    );
}
