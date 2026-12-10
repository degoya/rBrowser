use std::collections::HashMap;
use std::sync::Arc;

use rb_engine::ViewId;
use rb_plugin_host::{MAX_POSTS, PageBridge, PageScriptSource, world_name};
use serde_json::{Value, json};

use super::{Attached, Injected, PagePost, State};

fn bridge(id: &str) -> Arc<PageBridge> {
    Arc::new(PageBridge {
        plugin_id: id.to_owned(),
        world: world_name(id),
        binding: format!("__rbp_{id}"),
        receiver: format!("__rbr_{id}"),
        scripts: vec![PageScriptSource {
            run_at: "document-idle".to_owned(),
            path: "page/a.js".to_owned(),
            text: "1;".to_owned(),
        }],
    })
}

impl State {
    /// [`State::answer`] as the newest answer so far.
    fn answer_now(
        &mut self,
        plugin: &str,
        needed: Option<bool>,
        posts: Vec<PagePost>,
    ) -> Vec<PagePost> {
        let at = self.newest.values().max().copied().unwrap_or(0) + 1;
        self.answer(plugin, needed, posts, at)
    }
}

fn ids(state: &State) -> Vec<String> {
    state
        .plugins
        .iter()
        .map(|bridge| bridge.plugin_id.clone())
        .collect()
}

/// Two views, one session each.
fn with_views(enabled: Vec<Arc<PageBridge>>) -> State {
    let mut state = State::default();
    for (session, view) in [("S1", 1), ("S2", 2)] {
        state.sessions.insert(
            session.to_owned(),
            Attached {
                view: ViewId(view),
                scripts: HashMap::new(),
            },
        );
    }
    state.set_enabled(enabled);
    state
}

fn post(view: Option<u32>, message: Value) -> (Option<ViewId>, Value) {
    (view.map(ViewId), message)
}

#[test]
fn an_enabled_plugin_runs_until_its_component_says_it_is_not_needed() {
    let mut state = with_views(vec![bridge("a"), bridge("b")]);
    assert_eq!(ids(&state), ["a", "b"]);
    assert!(state.answer_now("a", None, Vec::new()).is_empty());
    assert_eq!(ids(&state), ["a", "b"], "no verdict changes nothing");
    let dropped = state.answer_now("a", Some(false), vec![post(None, json!("late"))]);
    assert!(
        dropped.is_empty(),
        "the posts of an answer that says not needed are dropped"
    );
    assert_eq!(ids(&state), ["b"]);
    assert!(state.waiting.is_empty());
}

#[test]
fn a_running_plugins_posts_are_delivered_at_once() {
    let mut state = with_views(vec![bridge("a")]);
    let posts = vec![post(None, json!(1)), post(Some(2), json!(2))];
    assert_eq!(state.answer_now("a", None, posts.clone()), posts);
    assert_eq!(state.answer_now("a", Some(true), posts.clone()), posts);
    assert!(state.waiting.is_empty());
}

#[test]
fn a_post_wakes_an_idle_plugin_and_waits_in_the_sessions_it_is_for() {
    let mut state = with_views(vec![bridge("a")]);
    state.answer_now("a", Some(false), Vec::new());
    let now = state.answer_now(
        "a",
        None,
        vec![post(Some(2), json!("two")), post(None, json!("all"))],
    );
    assert!(now.is_empty());
    assert_eq!(ids(&state), ["a"]);
    assert_eq!(state.take_waiting("S2", "a"), [json!("two"), json!("all")]);
    assert_eq!(state.take_waiting("S1", "a"), [json!("all")]);
    assert!(state.take_waiting("S1", "a").is_empty(), "taken once");
}

#[test]
fn a_verdict_true_wakes_an_idle_plugin_without_posts() {
    let mut state = with_views(vec![bridge("a")]);
    state.answer_now("a", Some(false), Vec::new());
    assert!(state.plugins.is_empty());
    state.answer_now("a", Some(true), Vec::new());
    assert_eq!(ids(&state), ["a"]);
    assert!(state.waiting.is_empty());
}

#[test]
fn a_replaced_or_re_enabled_plugin_is_needed_again() {
    let first = bridge("a");
    let mut state = with_views(vec![first.clone()]);
    state.answer_now("a", Some(false), Vec::new());
    state.set_enabled(vec![first.clone()]);
    assert!(state.plugins.is_empty(), "the same bridge stays idle");
    state.set_enabled(vec![bridge("a")]);
    assert_eq!(ids(&state), ["a"], "a new bridge under the id runs");

    let mut state = with_views(vec![first.clone()]);
    state.answer_now("a", Some(false), Vec::new());
    state.set_enabled(Vec::new());
    state.set_enabled(vec![first]);
    assert_eq!(ids(&state), ["a"], "switched off and on again it runs");
}

#[test]
fn an_answer_of_a_plugin_not_enabled_changes_nothing() {
    let mut state = with_views(vec![bridge("a")]);
    let posts = vec![post(None, json!(1))];
    assert_eq!(state.answer_now("ghost", Some(false), posts.clone()), posts);
    assert!(state.answer_now("ghost", Some(true), Vec::new()).is_empty());
    assert_eq!(ids(&state), ["a"]);
    assert!(state.idle.is_empty());
}

#[test]
fn the_waiting_posts_keep_the_newest_and_go_with_their_session_or_plugin() {
    let mut state = with_views(vec![bridge("a"), bridge("b")]);
    state.answer_now("b", Some(false), Vec::new());
    for n in 0..(MAX_POSTS + 4) {
        state.hold("a", None, json!(n));
    }
    state.answer_now("b", None, vec![post(None, json!("b"))]);
    let held = state.take_waiting("S1", "a");
    assert_eq!(held.len(), MAX_POSTS);
    assert_eq!(held[0], json!(4), "the oldest are dropped");
    state.drop_session("S2");
    assert!(state.take_waiting("S2", "a").is_empty());
    assert!(state.take_waiting("S2", "b").is_empty());
    state.set_enabled(vec![bridge("a")]);
    assert!(
        state.take_waiting("S1", "b").is_empty(),
        "a plugin no longer enabled waits for nothing"
    );
}

// Code review of wave 100-w12: a verdict computed before a switch on but delivered after it is
// stale; so is one from before the trust or the project changed.
#[test]
fn a_verdict_older_than_the_plugins_newest_answer_is_dropped() {
    let mut state = with_views(vec![bridge("a")]);
    state.answer("a", Some(false), Vec::new(), 1);
    state.answer("a", None, vec![post(None, json!("on"))], 3);
    let late = state.answer("a", Some(false), vec![post(None, json!("old"))], 2);
    assert_eq!(ids(&state), ["a"], "the older false is dropped");
    assert_eq!(
        late,
        [post(None, json!("old"))],
        "its posts reach running scripts only"
    );
    // An answer without a verdict or posts is no newer state.
    state.answer("a", None, Vec::new(), 9);
    state.answer("a", Some(false), Vec::new(), 4);
    assert!(state.plugins.is_empty());
}

#[test]
fn a_stale_post_does_not_wake_an_idle_plugin() {
    let mut state = with_views(vec![bridge("a")]);
    state.answer("a", Some(false), Vec::new(), 5);
    let now = state.answer("a", None, vec![post(None, json!("old"))], 4);
    assert_eq!(now.len(), 1);
    assert!(state.plugins.is_empty());
    assert!(state.waiting.is_empty());
}

#[test]
fn waking_every_plugin_makes_the_verdicts_before_it_stale() {
    let mut state = with_views(vec![bridge("a"), bridge("b")]);
    state.answer("a", Some(false), Vec::new(), 1);
    state.answer("b", Some(false), Vec::new(), 2);
    assert!(state.plugins.is_empty());
    state.wake_all(3);
    assert_eq!(ids(&state), ["a", "b"]);
    state.answer("a", Some(false), Vec::new(), 2);
    assert_eq!(ids(&state), ["a", "b"]);
    state.answer("a", Some(false), Vec::new(), 4);
    assert_eq!(ids(&state), ["b"]);
}

#[test]
fn a_sessions_plan_takes_out_what_no_longer_runs_and_injects_what_it_lacks() {
    let old = bridge("a");
    let kept = bridge("b");
    let mut state = with_views(vec![old.clone(), kept.clone()]);
    let injected = |bridge: &Arc<PageBridge>, identifier: &str| Injected {
        bridge: bridge.clone(),
        identifier: identifier.to_owned(),
    };
    let scripts = &mut state.sessions.get_mut("S1").expect("S1").scripts;
    scripts.insert("a".to_owned(), injected(&old, "1"));
    scripts.insert("b".to_owned(), injected(&kept, "2"));
    let plan = state.plan("S1").expect("a plan");
    assert!(plan.stale.is_empty() && plan.missing.is_empty());
    assert_eq!(state.plan("S2").expect("a plan").missing.len(), 2);
    assert!(state.plan("S9").is_none());

    let replaced = bridge("a");
    state.set_enabled(vec![replaced.clone(), kept]);
    let plan = state.plan("S1").expect("a plan");
    assert_eq!(plan.view, ViewId(1));
    assert_eq!(plan.stale.len(), 1);
    assert_eq!(plan.stale[0].identifier, "1");
    assert_eq!(plan.missing.len(), 1);
    assert!(Arc::ptr_eq(&plan.missing[0], &replaced));

    state.answer("b", Some(false), Vec::new(), 1);
    let stale: Vec<String> = state
        .plan("S1")
        .expect("a plan")
        .stale
        .iter()
        .map(|injected| injected.identifier.clone())
        .collect();
    assert_eq!(
        stale.len(),
        2,
        "an idle plugin's script goes too: {stale:?}"
    );
}
