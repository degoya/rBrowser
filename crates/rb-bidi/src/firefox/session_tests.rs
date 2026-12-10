use rb_engine::test_support::conformance::sample_spec;
use rb_engine::{Engine, EngineKind, ViewId};

use super::CREATE_ATTEMPTS;
use crate::firefox::test_util::engine;
use crate::testing::FakeFirefox;

/// Firefox replaced the new window's first context while `browsingContext.create` waited for it
/// (RB-100-29, K11 on the runner): the view starts on the next try, and the window the failed
/// try left behind is closed - one window stays, the view's own.
#[tokio::test]
async fn a_window_whose_context_firefox_discarded_is_opened_again_and_the_orphan_closed() {
    let fake = FakeFirefox::start().await;
    fake.discard_creates(1);
    let engine = engine(&fake, "");
    engine
        .create_view(&sample_spec(EngineKind::Firefox, 2))
        .await
        .expect("the view starts on the second try");
    assert_eq!(fake.calls("browsingContext.create").len(), 2);
    let context = engine.view_state(ViewId(2)).expect("state").context.clone();
    assert_eq!(fake.open_contexts(), vec![context]);
}

#[tokio::test]
async fn a_firefox_that_always_discards_the_window_gives_up_after_a_fixed_number_of_tries() {
    let fake = FakeFirefox::start().await;
    fake.discard_creates(usize::MAX);
    let engine = engine(&fake, "");
    let error = match engine
        .create_view(&sample_spec(EngineKind::Firefox, 2))
        .await
    {
        Ok(_) => panic!("the view does not start"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("no such frame"), "{error}");
    assert_eq!(fake.calls("browsingContext.create").len(), CREATE_ATTEMPTS);
    assert_eq!(
        fake.open_contexts(),
        vec!["initial".to_owned()],
        "no window of a failed try stays open"
    );
    assert!(engine.view_state(ViewId(2)).is_none());
}

#[tokio::test]
async fn another_refusal_of_the_window_is_not_tried_again() {
    let fake = FakeFirefox::start().await;
    fake.refuse("browsingContext.create", "invalid argument");
    let engine = engine(&fake, "");
    assert!(
        engine
            .create_view(&sample_spec(EngineKind::Firefox, 2))
            .await
            .is_err()
    );
    assert_eq!(fake.calls("browsingContext.create").len(), 1);
}

/// The cleanup after a discarded try closes only what the try left: the window of a view that
/// was open before stays (window creation is serialised).
#[tokio::test]
async fn a_discarded_try_leaves_the_windows_of_other_views_open() {
    let fake = FakeFirefox::start().await;
    let engine = engine(&fake, "");
    engine
        .create_view(&sample_spec(EngineKind::Firefox, 1))
        .await
        .expect("the first view");
    let first = engine.view_state(ViewId(1)).expect("state").context.clone();
    fake.discard_creates(1);
    engine
        .create_view(&sample_spec(EngineKind::Firefox, 2))
        .await
        .expect("the second view starts on its second try");
    let second = engine.view_state(ViewId(2)).expect("state").context.clone();
    assert_eq!(fake.calls("browsingContext.create").len(), 3);
    let mut expected = vec![first, second];
    expected.sort();
    assert_eq!(fake.open_contexts(), expected);
}

/// RB-100-32: the start's steps are measured apart - the launch until Firefox printed its
/// endpoint, then the session - and together they are the whole start.
#[tokio::test]
async fn a_start_measures_its_launch_and_its_session_apart() {
    let fake = FakeFirefox::start().await;
    let started = std::time::Instant::now();
    let (browser, _events) = super::Browser::start(fake.launcher().as_ref())
        .await
        .expect("started");
    let whole = started.elapsed();
    let times = browser.start_times;
    assert!(
        times.launch + times.session <= whole,
        "{times:?} in {whole:?}"
    );
    assert!(times.session > std::time::Duration::ZERO, "{times:?}");
    browser.stop().await;
}
