use super::{PLUGIN_ACTIVE_SETTING, is_active};
use crate::test_support::MemoryHost;

#[test]
fn the_key_names_the_other_plugin() {
    assert_eq!(PLUGIN_ACTIVE_SETTING, "plugins.active.");
}

#[test]
fn a_plugin_is_active_only_when_the_host_answers_true() {
    let mut host = MemoryHost::new();
    assert!(
        !is_active(&mut host, "error-report"),
        "a host that does not answer"
    );
    host.settings
        .insert("plugins.active.error-report".to_owned(), "true".to_owned());
    host.settings.insert(
        "plugins.active.structured-data".to_owned(),
        "false".to_owned(),
    );
    host.settings
        .insert("plugins.active.odd".to_owned(), "\"true\"".to_owned());
    assert!(is_active(&mut host, "error-report"));
    assert!(!is_active(&mut host, "structured-data"));
    assert!(!is_active(&mut host, "odd"));
    assert!(!is_active(&mut host, "seo"));
}
