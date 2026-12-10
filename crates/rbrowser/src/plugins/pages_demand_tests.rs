//! RB-090-37: page scripts only while their plugin needs them.

use serde_json::json;

use super::tests::{binding, bridge, context_created, evaluated, setup};
use super::*;
use crate::cdp::fake::FakeBrowser;
use crate::test_support::until;

fn scripts_in(fake: &FakeBrowser, session: &str) -> usize {
    fake.sent("Page.addScriptToEvaluateOnNewDocument")
        .iter()
        .filter(|message| message["sessionId"] == session)
        .count()
}

/// [`PluginPages::deliver`] as the newest answer.
fn deliver(pages: &PluginPages, plugin: &str, needed: Option<bool>, posts: Vec<PagePost>) {
    pages.deliver(plugin, needed, posts, pages.stamp());
}

fn removed(fake: &FakeBrowser) -> Vec<Value> {
    fake.sent("Page.removeScriptToEvaluateOnNewDocument")
}

fn expression(message: &Value) -> String {
    message["params"]["expression"].to_string()
}

// The acceptance test of RB-090-37: a plugin without active use injects nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_its_component_does_not_need_injects_nothing() {
    let (fake, _inbox, pages) = setup();
    pages.set_plugins(vec![bridge("hello")]);
    pages.attach(ViewId(1), "S1").await;
    fake.emit(context_created("S1", 11, "rbplugin-hello"));
    let wait = pages.clone();
    until(move || !lock(&wait.state).contexts.is_empty()).await;

    deliver(&pages, "hello", Some(false), Vec::new());
    until(|| {
        !fake
            .sent("Page.removeScriptToEvaluateOnNewDocument")
            .is_empty()
            && !evaluated(&fake).is_empty()
    })
    .await;
    assert!(expression(&evaluated(&fake)[0]).contains("\\\"stop\\\":true"));
    assert!(pages.plugins().is_empty());

    // A view opened, and a reconnect, get neither the script nor the binding.
    pages.attach(ViewId(2), "S2").await;
    pages.attach(ViewId(1), "S9").await;
    assert_eq!(scripts_in(&fake, "S2") + scripts_in(&fake, "S9"), 0);
    assert!(
        fake.sent("Runtime.addBinding")
            .iter()
            .all(|message| message["sessionId"] == "S1")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_post_brings_an_idle_plugin_into_every_view_and_reaches_it_once_it_runs() {
    let (fake, _inbox, pages) = setup();
    pages.set_plugins(vec![bridge("hello")]);
    deliver(&pages, "hello", Some(false), Vec::new());
    pages.attach(ViewId(1), "S1").await;
    pages.attach(ViewId(2), "S2").await;
    assert!(
        fake.sent("Page.addScriptToEvaluateOnNewDocument")
            .is_empty()
    );

    deliver(
        &pages,
        "hello",
        None,
        vec![(Some(ViewId(2)), json!("two")), (None, json!("all"))],
    );
    until(|| scripts_in(&fake, "S1") == 1 && scripts_in(&fake, "S2") == 1).await;
    for script in fake.sent("Page.addScriptToEvaluateOnNewDocument") {
        assert_eq!(
            script["params"]["runImmediately"], true,
            "the current documents too"
        );
    }
    assert!(evaluated(&fake).is_empty(), "held until the script runs");

    // The script's first call from its world: it listens, the posts for its view follow.
    fake.emit(context_created("S2", 21, "rbplugin-hello"));
    fake.emit(binding("S2", "__rbp_hello", 21, "e:1"));
    until(|| evaluated(&fake).len() == 2).await;
    let sent = evaluated(&fake);
    assert!(
        sent.iter()
            .all(|message| message["params"]["contextId"] == 21)
    );
    assert!(expression(&sent[0]).contains("two"));
    assert!(expression(&sent[1]).contains("all"));

    fake.emit(context_created("S1", 11, "rbplugin-hello"));
    fake.emit(binding("S1", "__rbp_hello", 11, "e:1"));
    until(|| evaluated(&fake).len() == 3).await;
    assert_eq!(evaluated(&fake)[2]["params"]["contextId"], 11);
    assert!(expression(&evaluated(&fake)[2]).contains("all"));

    // Delivered once: the next call's answer is the only thing that follows.
    fake.emit(binding("S1", "__rbp_hello", 11, "s5:1"));
    until(|| evaluated(&fake).len() == 4).await;
    assert!(expression(&evaluated(&fake)[3]).contains("\\\"reply\\\":5"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_verdict_true_brings_the_scripts_back_and_false_drops_the_answers_posts() {
    let (fake, _inbox, pages) = setup();
    pages.set_plugins(vec![bridge("hello")]);
    pages.attach(ViewId(1), "S1").await;
    fake.emit(context_created("S1", 11, "rbplugin-hello"));
    let wait = pages.clone();
    until(move || !lock(&wait.state).contexts.is_empty()).await;

    deliver(&pages, "hello", Some(false), vec![(None, json!("late"))]);
    until(|| !evaluated(&fake).is_empty()).await;
    deliver(&pages, "hello", Some(true), Vec::new());
    until(|| scripts_in(&fake, "S1") == 2).await;
    assert_eq!(pages.plugins().len(), 1);
    assert!(
        evaluated(&fake)
            .iter()
            .all(|message| !expression(message).contains("late"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_settings_change_wakes_an_idle_plugin_but_a_bare_post_does_not() {
    // RB-090-58: a setting can switch a plugin's feature on (the simulators' `default`), so the
    // settings post wakes an idle plugin (`settings_post`); `post` alone reaches running scripts.
    let (fake, _inbox, pages) = setup();
    pages.set_plugins(vec![bridge("hello")]);
    deliver(&pages, "hello", Some(false), Vec::new());
    pages.attach(ViewId(1), "S1").await;
    let settings = json!({ "$settings": true });
    pages.post("hello", None, &settings).await;
    assert!(pages.plugins().is_empty());
    assert!(evaluated(&fake).is_empty());

    deliver(&pages, "hello", None, vec![(None, settings)]);
    assert_eq!(pages.plugins().len(), 1);
    until(|| scripts_in(&fake, "S1") == 1).await;
}

// Code review of wave 100-w12, finding 1: a verdict that comes while the scripts go in waits
// for them, then takes out every one - none is left to run in new documents.
#[tokio::test(flavor = "multi_thread")]
async fn a_verdict_while_the_scripts_go_in_leaves_no_script_behind() {
    let (fake, _inbox, pages) = setup();
    pages.set_plugins(vec![bridge("hello")]);
    deliver(&pages, "hello", Some(false), Vec::new());
    pages.attach(ViewId(1), "S1").await;
    pages.attach(ViewId(2), "S2").await;
    fake.hold("Page.addScriptToEvaluateOnNewDocument", Some("S2"));
    deliver(&pages, "hello", Some(true), Vec::new());
    until(|| scripts_in(&fake, "S2") == 1).await;
    deliver(&pages, "hello", Some(false), Vec::new());
    fake.release();
    until(|| {
        let added = fake.sent("Page.addScriptToEvaluateOnNewDocument").len();
        added > 0 && removed(&fake).len() == added
    })
    .await;
    assert!(pages.plugins().is_empty());
    let mut ids: Vec<String> = removed(&fake)
        .iter()
        .map(|message| message["params"]["identifier"].to_string())
        .collect();
    ids.sort();
    ids.dedup();
    assert_eq!(
        ids.len(),
        removed(&fake).len(),
        "each script taken out once"
    );
}

// The same for a view that opens while the plugin goes idle.
#[tokio::test(flavor = "multi_thread")]
async fn a_view_attached_while_the_plugin_goes_idle_keeps_no_script() {
    let (fake, _inbox, pages) = setup();
    pages.set_plugins(vec![bridge("hello")]);
    pages.attach(ViewId(1), "S1").await;
    fake.hold("Page.addScriptToEvaluateOnNewDocument", Some("S2"));
    let attaching = {
        let pages = pages.clone();
        tokio::spawn(async move { pages.attach(ViewId(2), "S2").await })
    };
    until(|| scripts_in(&fake, "S2") == 1).await;
    deliver(&pages, "hello", Some(false), Vec::new());
    fake.release();
    attaching.await.expect("attached");
    until(|| removed(&fake).len() == 2).await;
    let mut sessions: Vec<String> = removed(&fake)
        .iter()
        .map(|message| message["sessionId"].to_string())
        .collect();
    sessions.sort();
    assert_eq!(sessions, ["\"S1\"", "\"S2\""]);
}

// Finding 4: a verdict computed before a switch on but delivered after it changes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_verdict_older_than_a_switch_on_is_dropped() {
    let (fake, _inbox, pages) = setup();
    pages.set_plugins(vec![bridge("hello")]);
    pages.attach(ViewId(1), "S1").await;
    let early = pages.stamp();
    deliver(&pages, "hello", None, vec![(None, json!("on"))]);
    pages.deliver("hello", Some(false), Vec::new(), early);
    assert_eq!(pages.plugins().len(), 1);
    assert!(removed(&fake).is_empty());
}

// Finding 3: a change of the trust or the project wakes every idle plugin, and what its
// component said before is stale.
#[tokio::test(flavor = "multi_thread")]
async fn waking_every_plugin_injects_the_idle_ones_again() {
    let (fake, _inbox, pages) = setup();
    pages.set_plugins(vec![bridge("hello"), bridge("other")]);
    let early = pages.stamp();
    deliver(&pages, "hello", Some(false), Vec::new());
    deliver(&pages, "other", Some(false), Vec::new());
    pages.attach(ViewId(1), "S1").await;
    assert_eq!(scripts_in(&fake, "S1"), 0);
    pages.wake_all();
    until(|| scripts_in(&fake, "S1") == 2).await;
    pages.deliver("hello", Some(false), Vec::new(), early);
    assert_eq!(pages.plugins().len(), 2);
}
