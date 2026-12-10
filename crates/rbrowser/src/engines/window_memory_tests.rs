use std::collections::BTreeMap;
use std::time::Duration;

use rb_config::EngineKind;
use rb_engine::external::{Backoff, ExternalStatus, Placement, WindowRect, remember_key};
use rb_engine::test_support::FakeEngine;
use rb_engine::test_support::conformance::sample_spec;

use super::*;

const LEFT: WindowRect = WindowRect {
    x: -1500,
    y: 80,
    width: 390,
    height: 900,
};

const FAR: WindowRect = WindowRect {
    x: 1200,
    y: 300,
    width: 390,
    height: 600,
};

fn screen() -> Screen {
    let monitor = |x: i32| WindowRect {
        x,
        y: 0,
        width: 1920,
        height: 1040,
    };
    Screen {
        main: WindowRect {
            x: 0,
            y: 0,
            width: 1600,
            height: 1000,
        },
        monitors: vec![monitor(0), monitor(-1920)],
    }
}

/// The external windows with a fake Firefox, placed by `remember`.
fn windows() -> (Arc<ExternalWindows>, Arc<FakeEngine>) {
    let windows =
        ExternalWindows::new(Handle::current(), Backoff::default(), true, Arc::new(|| {}));
    let firefox = FakeEngine::new(EngineKind::Firefox);
    windows.set_engine(firefox.clone());
    windows.set_placement(Placement::Remember);
    (windows, firefox)
}

async fn running(windows: &ExternalWindows, view: u32) {
    let wait = async {
        while windows.view(ViewId(view)).map(|known| known.status) != Some(ExternalStatus::Running)
        {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(2), wait)
        .await
        .expect("running in time");
}

fn none(_: ViewId) -> bool {
    false
}

/// Two projects as [`project_key`] names them.
fn shop() -> String {
    project_key(Some(Path::new("/work/shop")))
}

fn blog() -> String {
    project_key(Some(Path::new("/work/blog")))
}

#[test]
fn a_project_has_a_short_stable_key_of_its_own() {
    let one = project_key(Some(Path::new("/work/shop")));
    assert_eq!(one.len(), 16);
    assert!(one.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(one, project_key(Some(Path::new("/work/shop"))), "stable");
    assert_ne!(one, project_key(Some(Path::new("/work/blog"))));
    assert_eq!(project_key(None), "none");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_window_opens_where_its_breakpoint_was_left_last_time() {
    let dir = tempfile::tempdir().expect("temp dir");
    let state = dir.path().join(store::STATE_FILE);
    let mut spec = sample_spec(EngineKind::Firefox, 4);
    spec.window = None;
    let key = remember_key(EngineKind::Firefox, &spec.breakpoint.id);
    store::remember_external_and_save(&state, &shop(), &[(key.clone(), LEFT)]).expect("saved");
    // Another project's window of the same breakpoint is not this one's.
    store::remember_external_and_save(&state, &blog(), &[(key, FAR)]).expect("saved");
    set_screen(screen());
    let (windows, firefox) = windows();
    prime(&windows);
    assert!(Memory::new(Some(&state)).follow(&windows, &shop()));
    windows.sync(vec![spec]);
    running(&windows, 4).await;
    assert_eq!(
        firefox.view(ViewId(4)).and_then(|fake| fake.window()),
        Some(LEFT)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_window_the_person_moved_is_written_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let state = dir.path().join(store::STATE_FILE);
    let (windows, firefox) = windows();
    windows.set_screen(screen());
    let spec = sample_spec(EngineKind::Firefox, 4);
    let key = remember_key(EngineKind::Firefox, &spec.breakpoint.id);
    windows.sync(vec![spec]);
    running(&windows, 4).await;
    // Two looks at where the app put it: the baseline, nothing written.
    for _ in 0..2 {
        assert_eq!(
            poll_and_keep(&windows, none, Some(state.clone()), &shop()).await,
            0
        );
    }
    assert!(!state.exists(), "nothing moved, nothing written");

    firefox.view(ViewId(4)).expect("opened").move_by_hand(LEFT);
    // Asked into its cell meanwhile: the app's doing, not kept.
    let asked_in = |view: ViewId| view == ViewId(4);
    assert_eq!(
        poll_and_keep(&windows, asked_in, Some(state.clone()), &shop()).await,
        0
    );
    assert_eq!(
        poll_and_keep(&windows, none, Some(state.clone()), &shop()).await,
        1
    );
    assert_eq!(
        store::load(&state).external_rects(&shop()),
        BTreeMap::from([(key, LEFT)])
    );
    assert_eq!(poll_and_keep(&windows, none, Some(state), &shop()).await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_opened_in_the_window_brings_its_own_windows() {
    let dir = tempfile::tempdir().expect("temp dir");
    let state = dir.path().join(store::STATE_FILE);
    let mut spec = sample_spec(EngineKind::Firefox, 4);
    spec.window = None;
    let key = remember_key(EngineKind::Firefox, &spec.breakpoint.id);
    store::remember_external_and_save(&state, &shop(), &[(key.clone(), LEFT)]).expect("saved");
    store::remember_external_and_save(&state, &blog(), &[(key, FAR)]).expect("saved");
    let (windows, firefox) = windows();
    windows.set_screen(screen());
    let memory = Memory::new(Some(&state));
    assert!(memory.follow(&windows, &shop()));
    assert!(
        !memory.follow(&windows, &shop()),
        "the same project: nothing read again"
    );
    assert_eq!(memory.project().as_deref(), Some(shop().as_str()));
    // `open_config` sets the other root and rebuilds: its views ask for the blog's windows.
    assert!(memory.follow(&windows, &blog()));
    windows.sync(vec![spec]);
    running(&windows, 4).await;
    assert_eq!(
        firefox.view(ViewId(4)).and_then(|fake| fake.window()),
        Some(FAR)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_state_file_another_project_keeps_none_of_the_old_windows() {
    let mut spec = sample_spec(EngineKind::Firefox, 4);
    spec.window = None;
    let key = remember_key(EngineKind::Firefox, &spec.breakpoint.id);
    let (windows, firefox) = windows();
    windows.set_screen(screen());
    windows.set_remembered(BTreeMap::from([(key, LEFT)]));
    assert!(Memory::new(None).follow(&windows, &blog()));
    windows.sync(vec![spec]);
    running(&windows, 4).await;
    assert_ne!(
        firefox.view(ViewId(4)).and_then(|fake| fake.window()),
        Some(LEFT)
    );
}
