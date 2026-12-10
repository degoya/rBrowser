use rb_engine::ViewId;
use rb_sync::{FrameworkInfo, FrameworkMessage};
use tokio::runtime::Handle;

use super::*;
use crate::cdp::fake::FakeBrowser;
use crate::host::state::default_config;
use crate::host::ui::recording::RecordingUi;

/// The host over a fake browser, which stays while the test runs: the hooks' CDP calls reach it.
fn host() -> (Arc<FakeBrowser>, Arc<Host>) {
    let (fake, router) = FakeBrowser::connect();
    let host = Host::new(Arc::new(RecordingUi::default()), router, Handle::current());
    host.open_config(default_config(), None).expect("opens");
    (fake, host)
}

fn vue() -> FrameworkMessage {
    FrameworkMessage {
        v: 1,
        top: true,
        frame: None,
        vue: Some(FrameworkInfo {
            version: None,
            hook: false,
            devtools: true,
        }),
        react: None,
    }
}

fn offered(host: &Host) -> Vec<ViewId> {
    host.framework_hooks()
        .frameworks()
        .iter()
        .map(|view| view.view)
        .collect()
}

/// RB-100-51: the `Closed` of view 99 was pushed out of the receiver by a later event; the lag
/// forgets every view that is not open. The sender is dropped before the loop runs: it reads
/// what is left and ends at `Closed`.
#[tokio::test(flavor = "multi_thread")]
async fn a_missed_close_is_forgotten_after_the_lag() {
    let (_fake, host) = host();
    let open = host.view_ids()[0];
    for (view, session) in [(open, "S1"), (ViewId(99), "S99")] {
        host.framework_hooks().attach(view, session).await;
        host.framework_hooks().on_report(view, &vue()).await;
    }
    assert_eq!(offered(&host), [open, ViewId(99)]);
    let (events, receiver) = broadcast::channel(1);
    events.send(ViewEvent::Closed(ViewId(99))).expect("sent");
    events.send(ViewEvent::Updated(open)).expect("sent");
    drop(events);
    follow_views(receiver, Arc::downgrade(&host)).await;
    assert_eq!(offered(&host), [open], "the closed view is forgotten");
}

/// A `Closed` that arrives forgets its view, the others stay.
#[tokio::test(flavor = "multi_thread")]
async fn a_closed_view_is_forgotten() {
    let (_fake, host) = host();
    let open = host.view_ids()[0];
    host.framework_hooks().attach(ViewId(99), "S99").await;
    host.framework_hooks().on_report(ViewId(99), &vue()).await;
    host.framework_hooks().attach(open, "S1").await;
    host.framework_hooks().on_report(open, &vue()).await;
    let (events, receiver) = broadcast::channel(8);
    events.send(ViewEvent::Closed(ViewId(99))).expect("sent");
    drop(events);
    follow_views(receiver, Arc::downgrade(&host)).await;
    assert_eq!(offered(&host), [open]);
}
