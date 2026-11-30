//! The bridge loads no module of the program folder (RB-099-40): neither CEF nor `rbrowser`
//! (whose `rbrowser.dll` is the app) may enter its dependency tree. Walked over Cargo.lock,
//! which lists every package with the dependencies of every kind and every platform - a superset
//! of what the binary links, so a package missing from it is missing from the binary.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The packages the bridge must never reach.
const FORBIDDEN: [&str; 3] = ["cef", "cef-dll-sys", "rbrowser"];

/// Every package of `lock` with the names of its dependencies.
fn graph(lock: &str) -> BTreeMap<String, BTreeSet<String>> {
    let document: toml::Table = lock.parse().expect("Cargo.lock is TOML");
    let packages = document
        .get("package")
        .and_then(toml::Value::as_array)
        .expect("Cargo.lock lists packages");
    let mut graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for package in packages {
        let name = package
            .get("name")
            .and_then(toml::Value::as_str)
            .expect("a package has a name")
            .to_owned();
        let dependencies = package
            .get("dependencies")
            .and_then(toml::Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(toml::Value::as_str)
                    // "name", "name version" or "name version (source)".
                    .filter_map(|entry| entry.split_whitespace().next())
                    .map(str::to_owned)
                    .collect::<BTreeSet<_>>()
            })
            .unwrap_or_default();
        graph.entry(name).or_default().extend(dependencies);
    }
    graph
}

/// Every package reachable from `start`, itself included.
fn reachable(graph: &BTreeMap<String, BTreeSet<String>>, start: &str) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut open = vec![start.to_owned()];
    while let Some(name) = open.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        if let Some(next) = graph.get(&name) {
            open.extend(next.iter().cloned());
        }
    }
    seen
}

fn workspace_lock() -> String {
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    std::fs::read_to_string(&lock).expect("the workspace's Cargo.lock")
}

#[test]
fn the_bridge_reaches_neither_cef_nor_the_app() {
    let graph = graph(&workspace_lock());
    assert!(
        graph.contains_key("rb-mcp-bridge"),
        "Cargo.lock lists the bridge"
    );
    let tree = reachable(&graph, "rb-mcp-bridge");
    let found: Vec<&str> = FORBIDDEN
        .iter()
        .copied()
        .filter(|name| tree.contains(*name))
        .collect();
    assert!(
        found.is_empty(),
        "the bridge's dependency tree holds {found:?}: its copy would load the program folder"
    );
}

/// The walk itself finds what it must: the app reaches CEF.
#[test]
fn the_walk_finds_cef_under_the_app() {
    let graph = graph(&workspace_lock());
    assert!(reachable(&graph, "rbrowser").contains("cef"));
}

#[test]
fn a_dependency_with_a_version_and_a_source_counts_by_its_name() {
    let lock = r#"
version = 4

[[package]]
name = "a"
version = "1.0.0"
dependencies = ["b 1.0.0", "c 2.0.0 (registry+https://github.com/rust-lang/crates.io-index)"]

[[package]]
name = "b"
version = "1.0.0"

[[package]]
name = "c"
version = "2.0.0"
dependencies = ["cef"]

[[package]]
name = "cef"
version = "1.0.0"
"#;
    let tree = reachable(&graph(lock), "a");
    assert_eq!(
        tree,
        ["a", "b", "c", "cef"]
            .iter()
            .map(|name| (*name).to_owned())
            .collect()
    );
}
