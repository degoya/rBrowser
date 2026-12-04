use serde_json::json;

use super::*;

fn config(start: &str, environment: &str) -> rb_config::ProjectConfig {
    serde_json::from_value(json!({
        "version": 1,
        "startUrl": start,
        "environments": [{ "id": "dev", "url": environment }],
    }))
    .expect("config")
}

fn origin(url: &str) -> Origin {
    Origin::of(url).expect("an origin")
}

#[test]
fn the_recorded_form_reads_back_as_the_same_origin() {
    let origins = project_origins(&config("http://localhost:3000/", "https://Shop.Test/x"));
    let texts = origin_texts(&origins);
    assert_eq!(texts, ["http://localhost:3000", "https://shop.test:443"]);
    for (text, original) in texts.iter().zip(&origins) {
        assert_eq!(&origin(text), original, "{text}");
    }
    assert_eq!(
        origin_texts(&[origin("http://[::1]:8080/")]),
        ["http://[::1]:8080"]
    );
}

/// RB-100-16: the origins the decision recorded open to the plugins; an environment a pull
/// points at a LAN host after the decision does not.
#[test]
fn an_environment_moved_after_the_decision_is_not_an_own_origin() {
    let at_decision = config("http://localhost:3000/", "http://localhost:8080/");
    let recorded = origin_texts(&project_origins(&at_decision));
    assert_eq!(
        local_origins(&at_decision, true, &recorded),
        project_origins(&at_decision),
        "the recorded origins still work"
    );

    let pulled = config("http://localhost:3000/", "http://192.168.1.20:8080/");
    assert_eq!(
        local_origins(&pulled, true, &recorded),
        [origin("http://localhost:3000/")],
        "the moved environment is foreign"
    );
    assert!(
        local_origins(&pulled, false, &recorded).is_empty(),
        "untrusted: none"
    );
    assert!(
        local_origins(&pulled, true, &[]).is_empty(),
        "a decision that recorded none grants none"
    );
}

/// The same host on another scheme or port is another origin.
#[test]
fn only_the_exact_recorded_origin_counts() {
    let recorded = vec!["https://shop.test:443".to_owned()];
    for url in ["http://shop.test/", "https://shop.test:8443/"] {
        assert!(
            local_origins(&config(url, url), true, &recorded).is_empty(),
            "{url}"
        );
    }
    assert_eq!(
        local_origins(
            &config("https://shop.test/a", "https://shop.test/b"),
            true,
            &recorded
        )
        .len(),
        1,
        "the start URL and the environment share the one origin"
    );
}
