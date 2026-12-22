use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use rb_config::ConfigFile;
use rb_mcp::{Backend as _, ConfigScope, LogStore, ToolFailure};
use serde_json::{Value, json};
use tokio::runtime::Handle;

use crate::cdp::lock;
use crate::mcp::backend::CoreBackend;
use crate::mcp::tests::{core, core_with_project};
use crate::settings_window::ONE_CHANGE;

fn on_disk(root: &Path, file: ConfigFile) -> Value {
    rb_config::read_json(&file.path(root)).expect("on disk")
}

/// Sets `key` of the project file's `layout`, as one change.
fn set_layout(backend: &CoreBackend, key: &str, value: Value) -> Result<Value, ToolFailure> {
    backend.change_config(Box::new(move |files| {
        let mut document = files.read(ConfigScope::Project)?;
        document["layout"][key] = value;
        files.write(ConfigScope::Project, &document)?;
        Ok(Value::Null)
    }))
}

/// RB-100-71, the lost update: a second change comes while the first has read the file and not
/// written it yet. It waits, reads what the first wrote, and both are in the file.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_changes_at_once_both_hold() {
    let dir = tempfile::tempdir().expect("temp dir");
    let core = core_with_project(dir.path());
    let first = CoreBackend::new(&core, Arc::new(LogStore::default()));
    let second = CoreBackend::new(&core, Arc::new(LogStore::default()));
    let (tx, rx) = mpsc::channel();
    let runtime = Handle::current();
    let mut beside = None;
    let mut wrote_beside = false;
    first
        .change_config(Box::new(|files| {
            let mut document = files.read(ConfigScope::Project)?;
            beside = Some(std::thread::spawn(move || {
                let _runtime = runtime.enter();
                let answer = set_layout(&second, "gap", json!(6));
                let _ = tx.send(());
                answer
            }));
            // A give-up wait, no bound: without the lock the second change is on disk by now.
            wrote_beside = rx.recv_timeout(Duration::from_millis(200)).is_ok();
            document["startUrl"] = json!("https://first.example/");
            files.write(ConfigScope::Project, &document)?;
            Ok(Value::Null)
        }))
        .expect("the first change");
    beside
        .expect("started")
        .join()
        .expect("joined")
        .expect("the second change");
    assert!(!wrote_beside, "the second change was written beside");
    let written = on_disk(dir.path(), ConfigFile::Project);
    assert_eq!(written["startUrl"], "https://first.example/", "{written}");
    assert_eq!(written["layout"]["gap"], 6, "{written}");
}

/// The same lock as the settings window, the layout and the bookmarks: while one of them
/// changes the config, an MCP change waits.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_waits_for_the_settings_window() {
    let dir = tempfile::tempdir().expect("temp dir");
    let core = core_with_project(dir.path());
    let backend = CoreBackend::new(&core, Arc::new(LogStore::default()));
    let runtime = Handle::current();
    let (tx, rx) = mpsc::channel();
    let one_change = lock(&ONE_CHANGE);
    let change = std::thread::spawn(move || {
        let _runtime = runtime.enter();
        let answer = set_layout(&backend, "gap", json!(6));
        let _ = tx.send(());
        answer
    });
    let wrote_beside = rx.recv_timeout(Duration::from_millis(200)).is_ok();
    drop(one_change);
    change.join().expect("joined").expect("written");
    assert!(!wrote_beside, "the change was written beside");
    assert_eq!(on_disk(dir.path(), ConfigFile::Project)["layout"]["gap"], 6);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_config_write_is_checked_before_it_lands() {
    let dir = tempfile::tempdir().expect("temp dir");
    let core = core_with_project(dir.path());
    let backend = CoreBackend::new(&core, Arc::new(LogStore::default()));
    set_layout(&backend, "gap", json!(6)).expect("a valid config is written");
    let written = on_disk(dir.path(), ConfigFile::Project);
    assert_eq!(written["layout"]["gap"], 6);
    let refused = backend
        .change_config(Box::new(|files| {
            let mut twice = files.read(ConfigScope::Project)?;
            let first = twice["breakpoints"][0].clone();
            twice["breakpoints"]
                .as_array_mut()
                .expect("a list")
                .push(first);
            files.write(ConfigScope::Project, &twice)?;
            Ok(Value::Null)
        }))
        .expect_err("a duplicate id");
    assert!(
        refused.message.contains("/breakpoints"),
        "{}",
        refused.message
    );
    assert_eq!(on_disk(dir.path(), ConfigFile::Project), written);
}

/// `breakpoint_remove` writes both files: when the second write is refused, what the first
/// wrote is in effect all the same.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_was_written_is_in_effect_when_a_later_step_fails() {
    let dir = tempfile::tempdir().expect("temp dir");
    let core = core_with_project(dir.path());
    let backend = CoreBackend::new(&core, Arc::new(LogStore::default()));
    let failure = backend
        .change_config(Box::new(|files| {
            let mut document = files.read(ConfigScope::Project)?;
            document["startUrl"] = json!("https://first.example/");
            files.write(ConfigScope::Project, &document)?;
            Err(ToolFailure::new("test.later", "a later step"))
        }))
        .expect_err("the later step");
    assert_eq!(failure.code, "test.later");
    assert_eq!(
        core.host().config().start_url.as_deref(),
        Some("https://first.example/")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_project_there_is_no_config_to_change() {
    let core = core();
    let backend = CoreBackend::new(&core, Arc::new(LogStore::default()));
    let failure = backend
        .change_config(Box::new(|files| files.read(ConfigScope::Project)))
        .expect_err("no project");
    assert_eq!(failure.code, "settings.rejected.no_project");
}
