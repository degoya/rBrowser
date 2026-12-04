use super::*;
use std::sync::Arc;

use crate::trust::{TRUST_FILE, TRUST_STORE_VERSION, TrustStore};

#[test]
fn a_missing_store_is_empty() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = load(&dir.path().join(TRUST_FILE)).expect("loads");
    assert_eq!(store.version, TRUST_STORE_VERSION);
    assert!(store.records.is_empty());
}

#[test]
fn an_update_writes_the_store_and_a_grant_replaces_the_roots_record() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("nested").join(TRUST_FILE);
    update(&path, |store| {
        store.grant(Path::new("C:/work/shop"), "aa", "2026-11-10T12:00:00Z");
    })
    .expect("writes");
    let written = update(&path, |store| {
        store.grant(Path::new("C:\\work\\shop\\"), "bb", "2026-11-11T12:00:00Z");
        store.grant(Path::new("C:/work/blog"), "cc", "2026-11-11T12:00:00Z");
    })
    .expect("writes");
    let loaded = load(&path).expect("loads");
    assert_eq!(loaded, written);
    assert_eq!(loaded.records.len(), 2, "{loaded:?}");
    let shop = loaded.record(Path::new("C:/work/shop")).expect("shop");
    assert_eq!(
        (shop.hash.as_str(), shop.root.as_str()),
        ("bb", "C:\\work\\shop\\")
    );
    let text = std::fs::read_to_string(&path).expect("reads");
    assert!(text.contains("\"decidedAt\""), "{text}");
}

#[test]
fn roots_compare_without_separator_and_trailing_slash_differences() {
    let mut store = TrustStore::default();
    store.grant(
        Path::new("\\\\wsl.localhost\\Ubuntu\\home\\me\\shop"),
        "aa",
        "t",
    );
    assert!(
        store
            .record(Path::new("//wsl.localhost/Ubuntu/home/me/shop/"))
            .is_some()
    );
    assert!(
        store
            .record(Path::new("//wsl.localhost/Ubuntu/home/me/shop2"))
            .is_none()
    );
    assert!(store.revoke(Path::new("//wsl.localhost/Ubuntu/home/me/shop")));
    assert!(store.records.is_empty());
}

#[test]
fn a_newer_store_is_refused_and_not_overwritten() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(TRUST_FILE);
    std::fs::write(&path, r#"{ "version": 99, "records": [] }"#).expect("write");
    assert!(matches!(
        load(&path),
        Err(ConfigError::UnsupportedVersion { found: 99, .. })
    ));
    assert!(update(&path, |store| store.records.clear()).is_err());
    assert!(
        std::fs::read_to_string(&path)
            .expect("reads")
            .contains("99")
    );
}

#[test]
fn a_broken_store_is_an_error_not_a_trust() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(TRUST_FILE);
    std::fs::write(&path, "{ not json").expect("write");
    assert!(load(&path).is_err());
    std::fs::write(&path, r#"{ "version": 1, "records": [{ "root": 1 }] }"#).expect("write");
    assert!(load(&path).is_err());
}

#[test]
fn concurrent_updates_lose_no_decision() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = Arc::new(dir.path().join(TRUST_FILE));
    let threads: Vec<_> = (0..8)
        .map(|n| {
            let path = path.clone();
            std::thread::spawn(move || {
                update(&path, |store| {
                    store.grant(Path::new(&format!("C:/work/p{n}")), "aa", "t");
                })
                .expect("writes");
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("joins");
    }
    assert_eq!(load(&path).expect("loads").records.len(), 8);
}

/// RB-100-16: a decision records the project's own origins of that moment.
#[test]
fn a_decision_records_its_own_origins_and_a_moved_one_keeps_them() {
    let shop = Path::new("C:/work/shop");
    let mut store = TrustStore::default();
    store.grant_with_origins(
        shop,
        "aa",
        "2026-12-04T10:00:00Z",
        vec![
            "https://shop.test:443".to_owned(),
            "http://localhost:3000".to_owned(),
        ],
    );
    let recorded = &store.record(shop).expect("trusted").origins;
    assert_eq!(
        recorded,
        &["http://localhost:3000", "https://shop.test:443"],
        "sorted, each once"
    );
    // An own write moves the decision to the new hash (`after_own_write`): the origins stay.
    store.grant(shop, "bb", "2026-12-04T10:00:00Z");
    let moved = store.record(shop).expect("trusted");
    assert_eq!(moved.hash, "bb");
    assert_eq!(moved.origins.len(), 2);
    // Revoked and trusted again by a grant alone: nothing recorded.
    assert!(store.revoke(shop));
    store.grant(shop, "cc", "2026-12-04T11:00:00Z");
    assert!(store.record(shop).expect("trusted").origins.is_empty());
}

/// RB-100-16: a record written before the origins were recorded grants no own origin; the
/// person trusts again for that.
#[test]
fn a_record_without_origins_grants_none() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(TRUST_FILE);
    std::fs::write(
        &path,
        r#"{ "version": 1, "records": [{ "root": "C:/work/shop", "hash": "aa",
             "decidedAt": "2026-11-10T12:00:00Z" }] }"#,
    )
    .expect("write");
    let store = load(&path).expect("loads");
    let record = store.record(Path::new("C:/work/shop")).expect("trusted");
    assert!(record.origins.is_empty());
    assert!(
        !record.origins_recorded,
        "a record of before RB-100-16 asks again"
    );
    let text = serde_json::to_string(record).expect("serializes");
    assert!(
        !text.contains("origins"),
        "an empty list is not written: {text}"
    );
}

/// RB-100-16: the person's own edit of the origins (the settings window) adds the origins it
/// brought and drops those it removed; an origin that was already there unrecorded - a pull -
/// stays unrecorded.
#[test]
fn an_own_edit_records_only_the_origins_it_brought() {
    let shop = Path::new("C:/work/shop");
    let mut store = TrustStore::default();
    let own = |list: &[&str]| {
        list.iter()
            .map(|o| (*o).to_owned())
            .collect::<Vec<String>>()
    };
    store.grant_with_origins(shop, "aa", "t", own(&["http://localhost:3000"]));
    let before = own(&["http://localhost:3000", "http://10.0.0.9:80"]);
    let after = own(&["http://10.0.0.9:80", "https://staging.shop.test:443"]);
    assert!(store.follow_own_edit(shop, &before, &after));
    assert_eq!(
        store.record(shop).expect("trusted").origins,
        own(&["https://staging.shop.test:443"]),
        "the pulled 10.0.0.9 stays foreign, the removed localhost goes"
    );
    assert!(
        !store.follow_own_edit(shop, &after, &after),
        "nothing changed"
    );
    assert!(
        !store.follow_own_edit(Path::new("C:/work/other"), &before, &after),
        "no decision, nothing to follow"
    );
    assert!(store.record(Path::new("C:/work/other")).is_none());
}

/// RB-100-16: a decision of before the origins were recorded trusts nothing until made again.
#[test]
fn a_decision_from_before_the_origins_were_recorded_asks_again() {
    use crate::trust::trust_state;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/untrusted-project");
    let hash = trust_state(&root, &TrustStore::default())
        .expect("state")
        .hash;
    let mut store = TrustStore::default();
    store.grant(&root, &hash, "2026-11-10T12:00:00Z");
    assert!(trust_state(&root, &store).expect("state").trusted);
    let text = serde_json::to_string(&store).expect("serializes");
    store = serde_json::from_str(&text.replace(",\"originsRecorded\":true", "")).expect("parses");
    assert!(!trust_state(&root, &store).expect("state").trusted);
    store.grant_with_origins(&root, &hash, "2026-12-04T12:00:00Z", Vec::new());
    assert!(trust_state(&root, &store).expect("state").trusted);
}
