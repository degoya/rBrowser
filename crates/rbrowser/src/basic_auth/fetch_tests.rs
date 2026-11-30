use rb_config::ProjectConfig;
use serde_json::json;

use super::*;
use crate::basic_auth::service::BasicAuth;
use crate::basic_auth::store::{Credential, MemoryStore};

fn config(listed: &[&str]) -> ProjectConfig {
    serde_json::from_value(json!({
        "version": 1,
        "environments": [
            { "id": "local", "url": "http://localhost:8080/" },
            { "id": "staging", "url": "https://staging.example.test/shop/" },
            { "id": "insecure", "url": "http://plain.example.test/" },
            { "id": "embedded", "url": "https://ada:pw@embedded.example.test/" }
        ],
        "basicAuth": { "environments": listed }
    }))
    .expect("config")
}

fn all() -> ProjectConfig {
    config(&["local", "staging", "insecure", "embedded"])
}

fn target(url: &str, config: &ProjectConfig) -> Option<String> {
    fetch_target(url, config).map(|found| found.environment)
}

#[test]
fn basic_auth_header_only_for_the_environment_origin() {
    let config = all();
    // The environment's exact origin, any path of it.
    assert_eq!(
        target("https://staging.example.test/robots.txt", &config).as_deref(),
        Some("staging")
    );
    assert_eq!(
        target("https://STAGING.example.test:443/shop/a?b=c", &config).as_deref(),
        Some("staging")
    );
    // Another host, a sub-domain, another port, another scheme: never.
    for url in [
        "https://example.test/",
        "https://cdn.staging.example.test/",
        "https://staging.example.test:8443/",
        "http://staging.example.test/",
        "https://staging.example.test.evil.test/",
    ] {
        assert_eq!(target(url, &config), None, "{url}");
    }
}

#[test]
fn plain_http_carries_it_only_to_this_machine() {
    let config = all();
    assert_eq!(
        target("http://localhost:8080/sitemap.xml", &config).as_deref(),
        Some("local")
    );
    assert_eq!(
        target("http://localhost:8081/", &config),
        None,
        "another port"
    );
    // An environment on plain http to another machine never carries a credential.
    assert_eq!(target("http://plain.example.test/", &config), None);
}

#[test]
fn an_address_with_user_info_or_an_environment_with_one_carries_nothing() {
    let config = all();
    assert_eq!(target("https://eve@staging.example.test/", &config), None);
    assert_eq!(target("https://embedded.example.test/", &config), None);
    assert_eq!(target("not a url", &config), None);
    assert_eq!(target("ftp://staging.example.test/", &config), None);
}

#[test]
fn an_environment_not_behind_basic_auth_carries_nothing() {
    assert_eq!(
        target("https://staging.example.test/", &config(&["local"])),
        None
    );
}

fn credential() -> Credential {
    Credential::new("ada", "fetch-test-password-1").expect("valid")
}

#[test]
fn the_stored_credential_signs_a_fetch_of_its_origin_only() {
    let auth = BasicAuth::new(Box::new(MemoryStore::default()));
    let config = config(&["staging"]);
    // Without a stored credential: nothing, and no question asked.
    assert!(
        auth.for_fetch("https://staging.example.test/", Some("p"), &config)
            .is_none()
    );
    auth.set("p", &config, "staging", &credential())
        .expect("stored");
    let signed = auth
        .for_fetch(
            "https://staging.example.test/robots.txt",
            Some("p"),
            &config,
        )
        .expect("signed");
    // `Basic base64("ada:fetch-test-password-1")`
    assert_eq!(
        signed.value_for("https://staging.example.test/sitemap.xml"),
        Some("Basic YWRhOmZldGNoLXRlc3QtcGFzc3dvcmQtMQ==")
    );
    // Every fetch may ask again: a fetch is not a view, nothing is counted.
    assert!(
        auth.for_fetch("https://staging.example.test/", Some("p"), &config)
            .is_some()
    );
    // Another origin, another project, no project: nothing.
    assert!(
        auth.for_fetch("https://example.test/", Some("p"), &config)
            .is_none()
    );
    assert!(
        auth.for_fetch("https://staging.example.test/", Some("q"), &config)
            .is_none()
    );
    assert!(
        auth.for_fetch("https://staging.example.test/", None, &config)
            .is_none()
    );
}

#[test]
fn the_header_goes_only_to_the_origin_it_was_made_for() {
    let origin = AuthOrigin::parse("https://staging.example.test/").expect("origin");
    let signed = Authorization::basic(origin, &credential());
    assert!(signed.value_for("https://staging.example.test/a").is_some());
    for url in [
        "https://staging.example.test:444/",
        "http://staging.example.test/",
        "https://other.example.test/",
        "https://ada:x@staging.example.test/",
    ] {
        assert_eq!(signed.value_for(url), None, "{url}");
    }
}

#[test]
fn debug_and_display_never_show_the_secret() {
    let origin = AuthOrigin::parse("https://staging.example.test/").expect("origin");
    let signed = Authorization::basic(origin, &credential());
    let shown = format!("{signed:?}");
    assert!(!shown.contains("fetch-test-password-1"), "{shown}");
    assert!(!shown.contains("YWRhOmZldGNo"), "{shown}");
    assert!(!shown.contains("ada"), "{shown}");
    assert!(
        shown.contains("https://staging.example.test:443"),
        "{shown}"
    );
    // The token is registered with rb_diag: a log line that carried it is masked.
    let line = rb_diag::redact::redact("sent YWRhOmZldGNoLXRlc3QtcGFzc3dvcmQtMQ== to it");
    assert!(
        !line.contains("YWRhOmZldGNoLXRlc3QtcGFzc3dvcmQtMQ=="),
        "{line}"
    );
}
