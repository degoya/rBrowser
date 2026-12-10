use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};

use rb_mcp::scripts::saved::{Head, SavedEntry};
use serde_json::json;

use super::*;

fn head(description: &str) -> Head {
    Head {
        description: description.to_owned(),
        params: json!({ "type": "object", "properties": { "url": { "type": "string" } } }),
        read_only: false,
    }
}

fn entry(name: &str, head: Result<Head, String>) -> SavedEntry {
    SavedEntry {
        name: name.to_owned(),
        path: format!(".rbrowser/scripts/{name}.js"),
        head,
    }
}

/// A fake catalogue: `overflow_check.js` (valid), `navigate.js` (a core tool's name) and
/// `broken.js` (a syntax error).
fn catalogue(enabled: bool, trusted: bool) -> SavedScripts {
    SavedScripts {
        enabled,
        trusted,
        entries: vec![
            entry(
                "broken",
                Err("script.syntax: unexpected token (line 2)".to_owned()),
            ),
            entry("navigate", Ok(head("Shadows a core tool."))),
            entry(
                "overflow_check",
                Ok(head("SECRET-DESCRIPTION of the views.")),
            ),
        ],
    }
}

fn states(list: &SavedScriptsList) -> Vec<(&str, SavedScriptState)> {
    list.scripts
        .iter()
        .map(|entry| (entry.name.as_str(), entry.state))
        .collect()
}

#[test]
fn a_trusted_workspace_with_code_mode_answers_offered_conflict_and_invalid_with_its_reason() {
    let list = list(7, &catalogue(true, true), &[], ".rbrowser/scripts", false);
    assert_eq!(list.request_id, 7);
    assert!(list.enabled && list.trusted && !list.bad_dir);
    assert_eq!(list.dir, ".rbrowser/scripts");
    assert_eq!(
        states(&list),
        [
            ("broken", SavedScriptState::Invalid),
            ("navigate", SavedScriptState::Conflict),
            ("overflow_check", SavedScriptState::Offered),
        ]
    );
    assert_eq!(
        list.scripts[0].reason.as_deref(),
        Some("script.syntax: unexpected token (line 2)")
    );
    assert_eq!(list.scripts[1].tool.as_deref(), Some("navigate"));
}

#[test]
fn an_untrusted_workspace_answers_names_and_states_without_a_head_or_a_reason() {
    let list = list(1, &catalogue(true, false), &[], ".rbrowser/scripts", false);
    assert_eq!(
        states(&list),
        [
            ("broken", SavedScriptState::Invalid),
            ("navigate", SavedScriptState::Conflict),
            ("overflow_check", SavedScriptState::Untrusted),
        ]
    );
    let wire = serde_json::to_string(&list).expect("serialises");
    assert!(!wire.contains("SECRET-DESCRIPTION"), "{wire}");
    assert!(!wire.contains("properties"), "{wire}");
    assert!(!wire.contains("unexpected token"), "{wire}");
}

#[test]
fn with_code_mode_off_a_valid_script_is_disabled() {
    let list = list(1, &catalogue(false, true), &[], ".rbrowser/scripts", false);
    assert_eq!(list.scripts[2].state, SavedScriptState::Disabled);
    assert!(!list.enabled);
}

#[test]
fn the_entries_are_those_of_script_tools_with_saved() {
    let saved = catalogue(true, true);
    let page = list(1, &saved, &[], ".rbrowser/scripts", false);
    let agent = rb_mcp::scripts::saved_list::list(&saved, &[]);
    assert_eq!(
        serde_json::to_value(&page.scripts).expect("serialises"),
        serde_json::to_value(&agent).expect("serialises")
    );
}

/// A source that answers its lists in turn, the last one again, and counts the looks.
struct Lists {
    lists: Mutex<VecDeque<Option<SavedScriptsList>>>,
    looks: AtomicUsize,
}

impl Lists {
    fn new(lists: Vec<Option<SavedScriptsList>>) -> Arc<Self> {
        Arc::new(Self {
            lists: Mutex::new(lists.into()),
            looks: AtomicUsize::new(0),
        })
    }
}

#[async_trait]
impl ListSource for Lists {
    async fn list(&self, _request_id: u32) -> Option<SavedScriptsList> {
        self.looks.fetch_add(1, Ordering::SeqCst);
        let mut lists = lock(&self.lists);
        if lists.len() > 1 {
            lists.pop_front().flatten()
        } else {
            lists.front().cloned().flatten()
        }
    }
}

fn names(names: &[&str]) -> SavedScriptsList {
    let saved = SavedScripts {
        enabled: true,
        trusted: true,
        entries: names
            .iter()
            .map(|name| entry(name, Ok(head("A script."))))
            .collect(),
    };
    list(3, &saved, &[], ".rbrowser/scripts", false)
}

fn sink() -> (
    Arc<Mutex<Vec<SavedScriptsList>>>,
    impl Fn(SavedScriptsList) + Send + 'static,
) {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&sent);
    (sent, move |list| lock(&into).push(list))
}

#[tokio::test(start_paused = true)]
async fn the_list_goes_out_at_once_and_again_only_when_it_changes() {
    let source = Lists::new(vec![
        Some(names(&["a"])),
        Some(names(&["a"])),
        Some(names(&["a", "b"])),
        Some(names(&["a", "b"])),
        Some(names(&["b"])),
    ]);
    let (sent, send) = sink();
    watch(source.clone(), 3, Duration::from_secs(10), send).await;
    let sent = lock(&sent);
    let shown: Vec<Vec<&str>> = sent
        .iter()
        .map(|list| {
            list.scripts
                .iter()
                .map(|entry| entry.name.as_str())
                .collect()
        })
        .collect();
    assert_eq!(shown, [vec!["a"], vec!["a", "b"], vec!["b"]]);
    assert!(sent.iter().all(|list| list.request_id == 3));
}

#[tokio::test(start_paused = true)]
async fn a_watch_looks_once_a_refresh_and_ends_with_its_lease() {
    let source = Lists::new(vec![Some(names(&["a"]))]);
    let (sent, send) = sink();
    watch(source.clone(), 3, REFRESH * 5, send).await;
    assert_eq!(source.looks.load(Ordering::SeqCst), 5);
    assert_eq!(lock(&sent).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_watch_ends_when_its_window_is_gone() {
    let source = Lists::new(vec![Some(names(&["a"])), None]);
    let (sent, send) = sink();
    watch(source.clone(), 3, WATCH_LEASE, send).await;
    assert_eq!(source.looks.load(Ordering::SeqCst), 2);
    assert_eq!(lock(&sent).len(), 1);
}

#[tokio::test]
async fn a_new_watch_ends_the_old_one_and_unwatch_ends_only_its_own() {
    let slot = Slot::default();
    let first = tokio::spawn(std::future::pending::<()>());
    let second = tokio::spawn(std::future::pending::<()>());
    slot.start(1, first.abort_handle());
    slot.start(2, second.abort_handle());
    assert!(
        first.await.is_err_and(|error| error.is_cancelled()),
        "replaced"
    );
    slot.stop(1);
    assert!(!second.is_finished(), "another page's number ends nothing");
    slot.stop(2);
    assert!(second.await.is_err_and(|error| error.is_cancelled()));
}

#[test]
fn only_saved_scripts_requests_are_its_own() {
    assert!(is_request(
        r#"{"type":"savedScripts","request":{"op":"watch","requestId":1}}"#
    ));
    assert!(!is_request(
        r#"{"type":"mcpSetup","request":{"op":"check","requestId":1}}"#
    ));
}
