use std::fs;

use serde_json::json;

use super::*;
use crate::trust::{TrustStore, load_trust_store, trust_state, update_trust_store};

/// A trusted project with a flow and a request, and the store that trusts it.
fn trusted_project() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path().join("project");
    fs::create_dir_all(root.join(".rbrowser/flows")).expect("mkdir");
    fs::create_dir_all(root.join(".rbrowser/api/users")).expect("mkdir");
    fs::write(
        root.join(".rbrowser/config.json"),
        r#"{ "version": 1, "environments": [{ "id": "dev", "url": "http://localhost:8000" }] }"#,
    )
    .expect("write");
    fs::write(root.join(".rbrowser/flows/login.ts"), "one").expect("write");
    fs::write(
        root.join(".rbrowser/api/users/list.http"),
        "GET http://localhost:8000/users\n",
    )
    .expect("write");
    let store = dir.path().join("trust.json");
    let state = trust_state(&root, &TrustStore::default()).expect("state");
    update_trust_store(&store, |decisions| {
        decisions.grant(&root, &state.hash, "2026-12-01T10:00:00Z");
    })
    .expect("granted");
    (dir, root)
}

fn store_of(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("trust.json")
}

fn trusted(root: &Path, store: &Path) -> bool {
    let decisions = load_trust_store(store).expect("store");
    trust_state(root, &decisions).expect("state").trusted
}

#[test]
fn a_request_the_app_saves_keeps_the_trust() {
    let (dir, root) = trusted_project();
    let store = store_of(&dir);
    let own = before_own_write(&root, &store, &[ProtectedKind::ApiRequests])
        .expect("checks")
        .expect("trusted");
    fs::write(
        root.join(".rbrowser/api/users/create.http"),
        "POST http://localhost:8000/users\n",
    )
    .expect("write");
    assert!(after_own_write(&own, &store).expect("checks"));
    assert!(trusted(&root, &store), "the person's own save asks nothing");
    let decided = load_trust_store(&store).expect("store");
    assert_eq!(
        decided
            .record(&root)
            .map(|record| record.decided_at.as_str()),
        Some("2026-12-01T10:00:00Z"),
        "the decision keeps its time"
    );
}

#[test]
fn a_change_beside_the_own_write_asks_again() {
    let (dir, root) = trusted_project();
    let store = store_of(&dir);
    let own = before_own_write(&root, &store, &[ProtectedKind::ApiRequests])
        .expect("checks")
        .expect("trusted");
    fs::write(root.join(".rbrowser/api/users/create.http"), "POST /\n").expect("write");
    // A pull lands meanwhile.
    fs::write(root.join(".rbrowser/flows/login.ts"), "two").expect("write");
    assert!(!after_own_write(&own, &store).expect("checks"));
    assert!(!trusted(&root, &store));
}

#[test]
fn a_part_of_another_kind_is_not_kept() {
    let (dir, root) = trusted_project();
    let store = store_of(&dir);
    let own = before_own_write(&root, &store, &[ProtectedKind::HostGrants])
        .expect("checks")
        .expect("trusted");
    fs::write(root.join(".rbrowser/api/users/create.http"), "POST /\n").expect("write");
    assert!(!after_own_write(&own, &store).expect("checks"));
    assert!(!trusted(&root, &store));
}

#[test]
fn a_host_grant_the_person_allows_keeps_the_trust() {
    let (dir, root) = trusted_project();
    let store = store_of(&dir);
    let own = before_own_write(&root, &store, &[ProtectedKind::HostGrants])
        .expect("checks")
        .expect("trusted");
    crate::write_json(
        &root.join(".rbrowser/config.local.json"),
        &json!({ "api-client": { "allowedHosts": ["api.example.com"] } }),
    )
    .expect("write");
    assert!(after_own_write(&own, &store).expect("checks"));
    assert!(trusted(&root, &store));
}

#[test]
fn an_untrusted_project_has_nothing_to_keep() {
    let (dir, root) = trusted_project();
    let store = store_of(&dir);
    fs::write(root.join(".rbrowser/flows/login.ts"), "pulled").expect("write");
    assert!(
        before_own_write(&root, &store, &[ProtectedKind::ApiRequests])
            .expect("checks")
            .is_none()
    );
    let missing = dir.path().join("none.json");
    assert!(
        before_own_write(&root, &missing, &[ProtectedKind::ApiRequests])
            .expect("checks")
            .is_none(),
        "no store, no trust"
    );
}

#[test]
fn a_revoked_decision_is_not_given_back() {
    let (dir, root) = trusted_project();
    let store = store_of(&dir);
    let own = before_own_write(&root, &store, &[ProtectedKind::ApiRequests])
        .expect("checks")
        .expect("trusted");
    update_trust_store(&store, |decisions| {
        decisions.revoke(&root);
    })
    .expect("revoked");
    fs::write(root.join(".rbrowser/api/users/create.http"), "POST /\n").expect("write");
    assert!(!after_own_write(&own, &store).expect("checks"));
    assert!(!trusted(&root, &store));
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_project_is_never_kept() {
    let (dir, root) = trusted_project();
    let store = store_of(&dir);
    let own = before_own_write(&root, &store, &[ProtectedKind::ApiRequests])
        .expect("checks")
        .expect("trusted");
    let outside = dir.path().join("outside.http");
    fs::write(&outside, "GET http://localhost/\n").expect("write");
    std::os::unix::fs::symlink(&outside, root.join(".rbrowser/api/linked.http")).expect("link");
    assert!(!after_own_write(&own, &store).expect("checks"));
    assert!(!trusted(&root, &store));
}
