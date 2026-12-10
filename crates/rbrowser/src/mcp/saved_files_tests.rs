use std::fs;
use std::path::Path;

use rb_config::trust::{TrustStore, trust_state, update_trust_store};
use rb_mcp::scripts::saved::{BAD_DIR, INVALID, NOT_FOUND, UNTRUSTED};

use super::*;

const HEAD: &str = "/* { \"description\": \"Answers the views with overflow.\", \
     \"params\": { \"type\": \"object\", \"properties\": { \"url\": { \"type\": \"string\" } }, \
     \"required\": [\"url\"] } } */\n";

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary folder");
    fs::create_dir_all(dir.path().join(".rbrowser/scripts")).expect("the folder");
    fs::write(
        dir.path().join(".rbrowser/config.json"),
        r#"{ "version": 1, "breakpoints": [{ "id": "mobile", "width": 375, "height": 812 }] }"#,
    )
    .expect("config");
    dir
}

fn write(root: &Path, relative: &str, text: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("the folder");
    }
    fs::write(path, text).expect("written");
}

#[test]
fn the_folder_is_the_protected_one_or_one_inside_it() {
    let root = Path::new("/p");
    assert_eq!(
        scripts_dir(root, ".rbrowser/scripts").expect("the default"),
        root.join(".rbrowser/scripts")
    );
    assert_eq!(
        scripts_dir(root, "./.rbrowser/scripts/team").expect("inside"),
        root.join(".rbrowser/scripts/team")
    );
    for dir in [
        "scripts",
        ".rbrowser/scripts-other",
        ".rbrowser/scripts/../flows",
        "/etc",
        "C:\\Windows",
        ".rbrowser",
        "",
    ] {
        let failure = scripts_dir(root, dir).expect_err(dir);
        assert_eq!(failure.code, BAD_DIR, "{dir}");
    }
}

#[cfg(unix)]
#[test]
fn a_folder_reached_through_a_link_is_refused() {
    let project = project();
    let outside = tempfile::tempdir().expect("a temporary folder");
    fs::remove_dir(project.path().join(".rbrowser/scripts")).expect("removed");
    std::os::unix::fs::symlink(outside.path(), project.path().join(".rbrowser/scripts"))
        .expect("a link");
    let failure = scripts_dir(project.path(), ".rbrowser/scripts").expect_err("a link");
    assert_eq!(failure.code, BAD_DIR);
}

#[test]
fn a_scan_lists_every_valid_name_with_its_head_or_why_not() {
    let project = project();
    let root = project.path();
    write(
        root,
        ".rbrowser/scripts/overflow_check.js",
        &format!("{HEAD}return [];"),
    );
    write(root, ".rbrowser/scripts/broken.js", "return 1;");
    write(
        root,
        ".rbrowser/scripts/Bad-Name.js",
        &format!("{HEAD}return 1;"),
    );
    write(root, ".rbrowser/scripts/notes.txt", "not a script");
    write(
        root,
        ".rbrowser/scripts/team/nested.js",
        &format!("{HEAD}return 1;"),
    );
    let found = scan(root, ".rbrowser/scripts");
    let names: Vec<&str> = found.iter().map(|(entry, _)| entry.name.as_str()).collect();
    assert_eq!(names, ["broken", "overflow_check"]);
    let (broken, _) = &found[0];
    assert_eq!(broken.path, ".rbrowser/scripts/broken.js");
    assert!(broken.head.is_err());
    let (overflow, code) = &found[1];
    assert_eq!(
        overflow.head.as_ref().map(|head| head.description.as_str()),
        Ok("Answers the views with overflow.")
    );
    assert!(
        code.as_deref()
            .is_some_and(|code| code.ends_with("return [];"))
    );
    assert!(scan(root, ".rbrowser/scripts/missing").is_empty());
    assert!(scan(root, "elsewhere").is_empty());
}

#[test]
fn a_file_too_long_is_listed_as_invalid_without_its_text() {
    let project = project();
    let root = project.path();
    let long = format!("{HEAD}{}", " ".repeat(rb_mcp::scripts::MAX_CODE_BYTES));
    write(root, ".rbrowser/scripts/long.js", &long);
    let found = scan(root, ".rbrowser/scripts");
    assert!(found[0].0.head.is_err());
    assert!(found[0].1.is_none());
}

#[test]
fn the_fingerprint_changes_with_a_file_added_changed_or_removed() {
    let project = project();
    let root = project.path();
    let folder = root.join(".rbrowser/scripts");
    let empty = fingerprint(&folder);
    write(root, ".rbrowser/scripts/a.js", "1");
    let added = fingerprint(&folder);
    assert_ne!(added, empty);
    write(root, ".rbrowser/scripts/a.js", "12");
    let changed = fingerprint(&folder);
    assert_ne!(changed, added);
    fs::remove_file(folder.join("a.js")).expect("removed");
    assert_eq!(fingerprint(&folder), empty);
    assert_eq!(
        fingerprint(&root.join("missing")),
        fingerprint(&root.join("absent"))
    );
}

#[test]
fn a_script_runs_only_in_a_trusted_workspace_read_as_it_is_now() {
    let project = project();
    let root = project.path();
    write(
        root,
        ".rbrowser/scripts/overflow_check.js",
        &format!("{HEAD}return [];"),
    );
    let store = tempfile::tempdir().expect("a temporary folder");
    let store = store.path().join("trust.json");

    let untrusted = read_trusted(root, ".rbrowser/scripts", Some(&store), "overflow_check")
        .expect_err("nobody trusted it");
    assert_eq!(untrusted.code, UNTRUSTED);
    let untrusted =
        read_trusted(root, ".rbrowser/scripts", None, "overflow_check").expect_err("no store");
    assert_eq!(untrusted.code, UNTRUSTED);

    trust(root, &store);
    let script =
        read_trusted(root, ".rbrowser/scripts", Some(&store), "overflow_check").expect("trusted");
    assert_eq!(script.name, "overflow_check");
    assert!(script.code.ends_with("return [];"));
    assert_eq!(script.head.params["required"], serde_json::json!(["url"]));

    // A change after the decision is no longer what the person trusted.
    write(
        root,
        ".rbrowser/scripts/overflow_check.js",
        &format!("{HEAD}return 1;"),
    );
    let changed = read_trusted(root, ".rbrowser/scripts", Some(&store), "overflow_check")
        .expect_err("changed");
    assert_eq!(changed.code, UNTRUSTED);
}

#[test]
fn an_unknown_bad_or_invalid_script_is_refused_with_its_code() {
    let project = project();
    let root = project.path();
    write(root, ".rbrowser/scripts/broken.js", "return 1;");
    let store = tempfile::tempdir().expect("a temporary folder");
    let store = store.path().join("trust.json");
    trust(root, &store);
    for name in ["missing", "../config", "Bad"] {
        let failure = read_trusted(root, ".rbrowser/scripts", Some(&store), name).expect_err(name);
        assert_eq!(failure.code, NOT_FOUND, "{name}");
    }
    let invalid =
        read_trusted(root, ".rbrowser/scripts", Some(&store), "broken").expect_err("no head");
    assert_eq!(invalid.code, INVALID);
    let bad = read_trusted(root, "elsewhere", Some(&store), "broken").expect_err("bad dir");
    assert_eq!(bad.code, BAD_DIR);
}

/// Trusts the project at `root` in its current form in the store at `store`, as the shell's
/// dialog does.
fn trust(root: &Path, store: &Path) {
    let hash = trust_state(root, &TrustStore::default())
        .expect("a state")
        .hash;
    update_trust_store(store, |trust| {
        trust.grant(root, &hash, "2026-12-10T10:00:00Z");
    })
    .expect("writes the store");
}
