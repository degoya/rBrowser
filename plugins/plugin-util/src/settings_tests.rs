use rb_plugin_api::test_support::MemoryHost;
use serde_json::json;

use super::*;

fn host(settings: &[(&str, &str)]) -> MemoryHost {
    let mut host = MemoryHost::new();
    for (key, text) in settings {
        host.settings.insert((*key).to_owned(), (*text).to_owned());
    }
    host
}

#[test]
fn a_value_reads_as_json_and_a_missing_or_broken_one_is_none() {
    let mut host = host(&[("a", "{\"b\":1}"), ("broken", "{")]);
    assert_eq!(value(&mut host, "a"), Some(json!({ "b": 1 })));
    assert_eq!(value(&mut host, "broken"), None);
    assert_eq!(value(&mut host, "missing"), None);
}

#[test]
fn a_flag_is_its_bool_or_the_default() {
    let mut host = host(&[("on", "true"), ("off", "false"), ("text", "\"yes\"")]);
    assert!(flag(&mut host, "on", false));
    assert!(!flag(&mut host, "off", true));
    assert!(flag(&mut host, "text", true));
    assert!(!flag(&mut host, "missing", false));
}

#[test]
fn a_number_outside_its_range_is_the_default() {
    let mut host = host(&[("n", "7"), ("big", "70"), ("neg", "-1"), ("text", "\"7\"")]);
    assert_eq!(number(&mut host, "n", 1..=10, 3), 7);
    assert_eq!(number(&mut host, "big", 1..=10, 3), 3);
    assert_eq!(number(&mut host, "neg", 0..=10, 3), 3);
    assert_eq!(number(&mut host, "text", 1..=10, 3), 3);
    assert_eq!(number(&mut host, "missing", 1..=10, 3), 3);
}
