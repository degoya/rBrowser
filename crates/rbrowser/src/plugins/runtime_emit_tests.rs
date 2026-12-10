//! RB-100-59: a page script's messages to its panels are bounded per plugin and view.

use std::time::{Duration, Instant};

use rb_engine::ViewId;
use rb_plugin_host::{PageBridge, PageScriptSource, PluginSource, world_name};
use serde_json::{Value, json};
use tokio::runtime::Handle;

use super::{BURST, EmitRate, LOG_EVERY, PER_SECOND};
use crate::cdp::fake::FakeBrowser;
use crate::cdp::lock;
use crate::plugins::pages::Inbox as _;
use crate::plugins::runtime::{Component, NoticeSink, PanelSink, Plugin, PluginRuntime, Sinks};

#[test]
fn a_burst_passes_up_to_the_bucket_and_the_rest_is_dropped_and_counted() {
    let rate = EmitRate::default();
    let now = Instant::now();
    let passed = (0..10_000)
        .filter(|_| rate.admit_at("relay", ViewId(1), now))
        .count();
    assert_eq!(passed, BURST as usize);
    assert_eq!(rate.dropped("relay"), 10_000 - u64::from(BURST));
}

#[test]
fn the_bucket_refills_at_its_rate() {
    let rate = EmitRate::default();
    let start = Instant::now();
    while rate.admit_at("relay", ViewId(1), start) {}
    let later = start + Duration::from_secs(1);
    let passed = (0..10_000)
        .filter(|_| rate.admit_at("relay", ViewId(1), later))
        .count();
    assert_eq!(passed, PER_SECOND as usize);
    // Never more than a full bucket, however long the quiet was.
    let much_later = later + Duration::from_secs(3_600);
    let passed = (0..10_000)
        .filter(|_| rate.admit_at("relay", ViewId(1), much_later))
        .count();
    assert_eq!(passed, BURST as usize);
}

#[test]
fn each_plugin_and_view_has_a_bucket_of_its_own() {
    let rate = EmitRate::default();
    let now = Instant::now();
    while rate.admit_at("relay", ViewId(1), now) {}
    assert!(rate.admit_at("relay", ViewId(2), now), "another view");
    assert!(rate.admit_at("overlays", ViewId(1), now), "another plugin");
    assert_eq!(rate.dropped("overlays"), 0);
    assert_eq!(rate.dropped("relay"), 1);
}

#[test]
fn a_drop_is_logged_at_most_once_an_interval() {
    let rate = EmitRate::default();
    let start = Instant::now();
    assert!(rate.note_drop_at("relay", start), "the first drop is told");
    for _ in 0..100 {
        assert!(!rate.note_drop_at("relay", start + Duration::from_secs(1)));
    }
    assert!(
        rate.note_drop_at("relay", start + LOG_EVERY),
        "the next interval"
    );
    assert!(
        rate.note_drop_at("overlays", start),
        "another plugin's first"
    );
    assert_eq!(rate.dropped("relay"), 102);
}

#[test]
fn full_buckets_are_forgotten_when_many_are_kept() {
    let rate = EmitRate::default();
    let now = Instant::now();
    for view in 0..1_000 {
        assert!(rate.admit_at("relay", ViewId(view), now));
    }
    let later = now + Duration::from_secs(60);
    assert!(rate.admit_at("relay", ViewId(0), later));
    assert!(rate.kept() <= super::MAX_KEPT + 1, "{}", rate.kept());
}

/// The usual traffic of the bundled page scripts (framework-devtools' relay is the most: one
/// message of `MAX_RELAY_CHARS` is 263 chunks at once; container-queries reports each resized
/// container a frame) is never dropped: two of the largest relay messages back to back, then a
/// frame's worth at 120 Hz for ten seconds.
#[test]
fn the_bundled_plugins_usual_traffic_is_never_dropped() {
    const LARGEST_RELAY_CHUNKS: u32 = 263;
    let rate = EmitRate::default();
    let start = Instant::now();
    for _ in 0..2 * LARGEST_RELAY_CHUNKS {
        assert!(rate.admit_at("framework-devtools", ViewId(1), start));
    }
    for frame in 0..1_200_u32 {
        let at = start + Duration::from_millis(u64::from(frame) * 1_000 / 120);
        for _ in 0..3 {
            assert!(rate.admit_at("framework-devtools", ViewId(1), at));
            assert!(rate.admit_at("container-queries", ViewId(1), at));
        }
    }
    assert_eq!(rate.dropped("framework-devtools"), 0);
    assert_eq!(rate.dropped("container-queries"), 0);
}

struct Silent;

#[async_trait::async_trait]
impl Component for Silent {
    async fn page_message(
        &self,
        _view: u32,
        _message: &Value,
    ) -> Result<String, rb_plugin_types::Failure> {
        Ok("{}".to_owned())
    }

    async fn run_command(
        &self,
        _command: &str,
        _args: &str,
    ) -> Result<String, rb_plugin_types::Failure> {
        Ok("{}".to_owned())
    }

    async fn call_tool(
        &self,
        _tool: &str,
        _args: &str,
    ) -> Result<String, rb_plugin_types::Failure> {
        Ok("{}".to_owned())
    }
}

fn relay() -> Plugin {
    Plugin {
        id: "relay".to_owned(),
        source: PluginSource::User,
        first_party: false,
        component: std::sync::Arc::new(Silent),
        bridge: Some(std::sync::Arc::new(PageBridge {
            plugin_id: "relay".to_owned(),
            world: world_name("relay"),
            binding: "__rbp_relay".to_owned(),
            receiver: "__rbr_relay".to_owned(),
            scripts: vec![PageScriptSource {
                run_at: "document-start".to_owned(),
                path: "page/a.js".to_owned(),
                text: "1;".to_owned(),
            }],
        })),
        console: false,
        network: false,
        status: false,
    }
}

/// A page script that sends 10,000 messages in one go: the shell gets what the bucket holds
/// (plus what it refilled while the loop ran), the counter names the rest.
#[tokio::test(flavor = "multi_thread")]
async fn a_flood_reaches_the_shell_only_as_far_as_the_bucket_allows() {
    let (_fake, router) = FakeBrowser::connect();
    let shell: std::sync::Arc<std::sync::Mutex<usize>> = std::sync::Arc::default();
    let sink = shell.clone();
    let panels: PanelSink = std::sync::Arc::new(move |_, _| *lock(&sink) += 1);
    let status: NoticeSink = std::sync::Arc::new(|_, _| {});
    let runtime = PluginRuntime::new(
        vec![relay()],
        router,
        Handle::current(),
        Sinks {
            panels,
            status,
            host: std::sync::Arc::new(|_, _| {}),
        },
    );
    let started = Instant::now();
    for index in 0..10_000 {
        runtime.emit("relay", ViewId(1), json!(index));
    }
    // What refilled while the loop ran: a bound that grows with the time taken, so a slow
    // machine makes it looser, never red.
    let refilled = started.elapsed().as_secs().saturating_add(1) * u64::from(PER_SECOND);
    let delivered = *lock(&shell);
    let dropped = runtime.emits_dropped("relay");
    assert!(delivered >= BURST as usize, "{delivered}");
    // wall-clock: allow (the time taken widens the bound: a slow run passes, never fails)
    assert!(
        (delivered as u64) <= u64::from(BURST) + refilled,
        "{delivered} passed"
    );
    assert_eq!(delivered as u64 + dropped, 10_000);
}
