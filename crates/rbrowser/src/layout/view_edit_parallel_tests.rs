//! Views added and removed at the same time (RB-100-71).

use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use rb_commands::CommandError;
use serde_json::{Value, json};
use tokio::runtime::Handle;

use super::tests::{local, ok, open, project};
use super::{ADD, ADD_SIZE, REMOVE, run};
use crate::control::Core;
use crate::layout::store;

type Answer = Result<Value, CommandError>;

/// Runs every command of `commands` on a thread of its own while another change of the config is
/// in progress, so all of them have begun before the first writes.
fn at_once(core: &Arc<Core>, commands: Vec<(&'static str, Value)>) -> Vec<Answer> {
    let one = store::one_change();
    let (tx, rx) = mpsc::channel::<()>();
    let running: Vec<JoinHandle<Answer>> = commands
        .into_iter()
        .map(|(id, args)| {
            let (core, tx, runtime) = (Arc::clone(core), tx.clone(), Handle::current());
            std::thread::spawn(move || {
                let _runtime = runtime.enter();
                let answer = run(&core, id, &args);
                let _ = tx.send(());
                answer
            })
        })
        .collect();
    // A give-up wait, no bound: none of them finishes beside the change in progress.
    assert!(
        rx.recv_timeout(Duration::from_millis(200)).is_err(),
        "a command ran beside another change"
    );
    drop(one);
    running
        .into_iter()
        .map(|thread| thread.join().expect("joined"))
        .collect()
}

fn hidden(dir: &tempfile::TempDir) -> Vec<String> {
    let mut hidden: Vec<String> =
        serde_json::from_value(local(dir)["layout"]["hidden"].clone()).expect("a list");
    hidden.sort();
    hidden
}

#[tokio::test(flavor = "multi_thread")]
async fn two_views_removed_at_once_are_both_hidden() {
    let (dir, setup) = project();
    let answers = at_once(
        &setup.core,
        vec![
            (REMOVE, json!({ "breakpoint": "tablet" })),
            (REMOVE, json!({ "breakpoint": "mobile" })),
        ],
    );
    for answer in answers {
        assert_eq!(answer.expect("removed")["changed"], json!(true));
    }
    assert_eq!(hidden(&dir), ["mobile", "tablet"]);
    assert_eq!(open(&setup.core), ["desktop"]);
}

/// Each of the two would leave the other's view; together they would leave none.
#[tokio::test(flavor = "multi_thread")]
async fn the_last_two_views_removed_at_once_leave_one() {
    let (dir, setup) = project();
    ok(&setup.core, REMOVE, json!({ "breakpoint": "desktop" }));
    let answers = at_once(
        &setup.core,
        vec![
            (REMOVE, json!({ "breakpoint": "tablet" })),
            (REMOVE, json!({ "breakpoint": "mobile" })),
        ],
    );
    let refused: Vec<String> = answers
        .into_iter()
        .filter_map(Result::err)
        .map(|error| error.to_string())
        .collect();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].contains("last view"), "{refused:?}");
    assert_eq!(hidden(&dir).len(), 2);
    assert_eq!(open(&setup.core).len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_view_added_a_size_added_and_a_view_removed_at_once_all_hold() {
    let (dir, setup) = project();
    ok(&setup.core, REMOVE, json!({ "breakpoint": "tablet" }));
    let answers = at_once(
        &setup.core,
        vec![
            (ADD, json!({ "breakpoint": "tablet" })),
            (ADD_SIZE, json!({ "width": 1024, "height": 768 })),
            (REMOVE, json!({ "breakpoint": "mobile" })),
        ],
    );
    for answer in answers {
        assert_eq!(answer.expect("done")["changed"], json!(true));
    }
    assert_eq!(hidden(&dir), ["mobile"]);
    assert_eq!(open(&setup.core), ["desktop", "tablet", "size-1024x768"]);
}
