use std::cell::Cell;

use rb_config::ProjectConfig;
use serde_json::{Value, json};

use super::{BASIC_AUTH_KEY, SIGNED_METHODS, with_basic_auth};
use crate::basic_auth::fetch::OriginCredential;
use crate::basic_auth::service::BasicAuth;
use crate::basic_auth::store::{Credential, MemoryStore};

const PASSWORD: &str = "sidecar-test-password-1";

fn config() -> ProjectConfig {
    serde_json::from_value(json!({
        "version": 1,
        "environments": [
            { "id": "local", "url": "http://localhost:8080/" },
            { "id": "staging", "url": "https://staging.example.test/shop/" },
            { "id": "insecure", "url": "http://plain.example.test/" }
        ],
        "basicAuth": { "environments": ["local", "staging", "insecure"] }
    }))
    .expect("config")
}

/// A service with a credential stored for `staging` and `local` in the project `p`.
fn service() -> BasicAuth {
    let auth = BasicAuth::new(Box::new(MemoryStore::default()));
    let credential = Credential::new("ada", PASSWORD).expect("valid");
    for id in ["staging", "local"] {
        auth.set("p", &config(), id, &credential).expect("stored");
    }
    auth
}

fn start(url: &str) -> Value {
    json!({ "url": url, "settings": {}, "$caller": "lighthouse" })
}

/// `params` signed through the service's selection for the project `p`.
fn signed(auth: &BasicAuth, method: &str, params: Value) -> Value {
    let config = config();
    with_basic_auth(params, method, |url| {
        auth.for_sidecar(url, Some("p"), &config)
    })
}

#[test]
fn only_lighthouse_start_is_signed() {
    assert_eq!(SIGNED_METHODS, ["lighthouse.start"]);
    let asked = Cell::new(false);
    for method in [
        "lighthouse.poll",
        "lighthouse.report",
        "lighthouse.status",
        "flows.run",
    ] {
        let out = with_basic_auth(start("https://staging.example.test/"), method, |_| {
            asked.set(true);
            None
        });
        assert!(out.get(BASIC_AUTH_KEY).is_none(), "{method}");
    }
    assert!(!asked.get(), "no other method looks a credential up");
}

#[test]
fn lighthouse_start_carries_the_credential_of_its_exact_origin() {
    let auth = service();
    let out = signed(
        &auth,
        "lighthouse.start",
        start("https://STAGING.example.test/shop/a?b=c"),
    );
    assert_eq!(
        out.get(BASIC_AUTH_KEY),
        Some(&json!({
            "origin": "https://staging.example.test:443",
            "username": "ada",
            "password": PASSWORD,
        }))
    );
    // The rest of the parameters is left as it was.
    assert_eq!(out.get("$caller"), Some(&json!("lighthouse")));
    assert_eq!(out.get("settings"), Some(&json!({})));
    // Plain http on this machine.
    let out = signed(&auth, "lighthouse.start", start("http://localhost:8080/"));
    assert_eq!(
        out.pointer("/$basicAuth/origin"),
        Some(&json!("http://localhost:8080"))
    );
}

#[test]
fn another_host_port_or_scheme_carries_nothing() {
    let auth = service();
    for url in [
        "https://example.test/",
        "https://cdn.staging.example.test/",
        "https://staging.example.test:8443/",
        "http://staging.example.test/",
        "https://staging.example.test.evil.test/",
        "http://localhost:8081/",
        "http://plain.example.test/",
        "https://eve@staging.example.test/",
        "not a url",
    ] {
        let out = signed(&auth, "lighthouse.start", start(url));
        assert!(out.get(BASIC_AUTH_KEY).is_none(), "{url}");
    }
    // A `url` that is no string, or none at all.
    for params in [
        json!({ "url": 7 }),
        json!({ "settings": {} }),
        json!({ "url": null }),
    ] {
        let out = signed(&auth, "lighthouse.start", params);
        assert!(out.get(BASIC_AUTH_KEY).is_none(), "{out}");
    }
}

#[test]
fn another_project_or_none_carries_nothing() {
    let auth = service();
    let config = config();
    for project in [Some("q"), None] {
        let out = with_basic_auth(
            start("https://staging.example.test/"),
            "lighthouse.start",
            |url| auth.for_sidecar(url, project, &config),
        );
        assert!(out.get(BASIC_AUTH_KEY).is_none(), "{project:?}");
    }
}

#[test]
fn a_key_the_plugin_set_is_removed_even_without_a_credential() {
    let forged = json!({ "origin": "https://evil.test", "username": "x", "password": "yyyy" });
    for method in ["lighthouse.start", "lighthouse.poll"] {
        let mut params = start("https://example.test/");
        params[BASIC_AUTH_KEY] = forged.clone();
        let out = with_basic_auth(params, method, |_| None);
        assert!(out.get(BASIC_AUTH_KEY).is_none(), "{method}");
    }
    // With a credential, the host's replaces the plugin's.
    let auth = service();
    let mut params = start("https://staging.example.test/");
    params[BASIC_AUTH_KEY] = forged;
    let out = signed(&auth, "lighthouse.start", params);
    assert_eq!(
        out.pointer("/$basicAuth/origin"),
        Some(&json!("https://staging.example.test:443"))
    );
}

#[test]
fn without_a_credential_nothing_is_added() {
    let auth = BasicAuth::new(Box::new(MemoryStore::default()));
    let out = signed(
        &auth,
        "lighthouse.start",
        start("https://staging.example.test/"),
    );
    assert_eq!(out, start("https://staging.example.test/"));
}

#[test]
fn parameters_that_are_no_object_pass_unchanged() {
    let out = with_basic_auth(json!([1, 2]), "lighthouse.start", |_| {
        panic!("no lookup for parameters without a url")
    });
    assert_eq!(out, json!([1, 2]));
}

#[test]
fn the_credential_never_shows_in_debug_and_its_password_is_masked_in_logs() {
    let auth = service();
    let found: OriginCredential = auth
        .for_sidecar("https://staging.example.test/", Some("p"), &config())
        .expect("stored");
    let shown = format!("{found:?}");
    assert!(!shown.contains(PASSWORD), "{shown}");
    assert!(!shown.contains("ada"), "{shown}");
    assert!(
        shown.contains("https://staging.example.test:443"),
        "{shown}"
    );
    let line = rb_diag::redact::redact(&format!("lighthouse.start failed with {PASSWORD}"));
    assert!(!line.contains(PASSWORD), "{line}");
}
