use std::sync::Arc;

use rb_mcp::{Backend as _, LogStore};

use super::key;
use crate::mcp::backend::CoreBackend;
use crate::mcp::tests::core;

fn served(rows: &[(&str, bool)]) -> Vec<(String, bool)> {
    rows.iter()
        .map(|(id, serves)| ((*id).to_owned(), *serves))
        .collect()
}

#[test]
fn the_same_plugins_give_the_same_generation() {
    let rows = served(&[("seo", true), ("outline", true)]);
    assert_eq!(key(3, Some(&rows)), key(3, Some(&rows.clone())));
    assert_eq!(key(0, None), key(0, None));
}

/// Everything the listing of the plugin tools reads changes the generation: a live load (the
/// snapshot's generation), the runtime's start, a plugin served or no longer (installed,
/// removed, its project trusted or no longer).
#[test]
fn every_input_of_the_tool_listing_changes_the_generation() {
    let rows = served(&[("seo", true), ("outline", true)]);
    let base = key(3, Some(&rows));
    assert_ne!(key(4, Some(&rows)), base, "a live load");
    assert_ne!(key(3, None), key(3, Some(&[])), "the runtime started");
    assert_ne!(key(3, None), base, "no runtime");
    assert_ne!(
        key(3, Some(&served(&[("seo", true), ("outline", false)]))),
        base,
        "a project plugin no longer trusted"
    );
    assert_ne!(
        key(3, Some(&served(&[("seo", true)]))),
        base,
        "a plugin removed"
    );
    assert_ne!(
        key(
            3,
            Some(&served(&[("seo", true), ("outline", true), ("a11y", true)]))
        ),
        base,
        "a plugin installed"
    );
    // The parts are told apart, not run together.
    assert_ne!(
        key(3, Some(&served(&[("ab", true), ("c", true)]))),
        key(3, Some(&served(&[("a", true), ("bc", true)])))
    );
}

/// The window's backend names a generation, and keeps it while nothing changes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_backend_names_a_steady_generation() {
    let core = core();
    let backend = CoreBackend::new(&core, Arc::new(LogStore::default()));
    let first = backend.plugin_tools_generation().expect("a generation");
    assert_eq!(backend.plugin_tools_generation(), Some(first));
}
