use std::collections::BTreeMap;

use serde::Deserialize;

use super::*;

#[test]
fn keys_follow_area_dot_thing() {
    for good in [
        "toolbar.reload",
        "config.error.duplicate_id",
        "settings.key.sync.leaderOnlySubmit.label",
        "plugin.seo-essentials.title",
    ] {
        assert!(is_well_formed_key(good), "{good}");
    }
    for bad in [
        "",
        "toolbar",
        "Toolbar.reload",
        "toolbar..reload",
        "toolbar.re load",
    ] {
        assert!(!is_well_formed_key(bad), "{bad}");
    }
}

/// A key segment the shell's catalogue would walk into an object's prototype is no key: the
/// window nests a plugin's keys into objects (RB-080-82, security review c20).
#[test]
fn a_key_never_names_a_prototype_segment() {
    for bad in [
        "plugin.demo.settings.constructor.prototype.x",
        "plugin.demo.constructor",
        "plugin.demo.prototype.label",
        "constructor.thing",
        "prototype.thing",
    ] {
        assert!(!is_well_formed_key(bad), "{bad}");
    }
    let locale =
        br#"{"plugin":{"demo-proto":{"settings":{"constructor":{"prototype":{"x":"polluted"}}}}}}"#;
    assert!(register_plugin_locale("demo-proto", "en", locale).is_err());
    // A segment that only contains the word stays a key.
    assert!(is_well_formed_key("plugin.demo.commands.constructors"));
}

#[test]
fn the_paths_are_fixed() {
    assert_eq!(CATALOGUE_PATH, "locales/en.json");
    assert_eq!(PARTS_DIR, "locales/parts");
    assert_eq!(part_path("RB-010-05"), "locales/parts/RB-010-05.json");
}

#[test]
fn the_compiled_catalogue_is_valid() {
    let parsed = Catalogue::from_json(CATALOGUE_JSON);
    assert!(parsed.is_ok(), "locales/en.json: {parsed:?}");
    assert_eq!(core_catalogue().len(), parsed.map(|c| c.len()).unwrap_or(0));
}

#[test]
fn a_missing_key_shows_itself() {
    assert_eq!(
        t("toolbar.no_such_key_anywhere"),
        "toolbar.no_such_key_anywhere"
    );
    assert_eq!(
        t_with("grid.no_such_key_anywhere", &[("count", "3")]),
        "grid.no_such_key_anywhere"
    );
    assert_eq!(
        t!("grid.no_such_key_anywhere", count = 3),
        "grid.no_such_key_anywhere"
    );
}

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
    invalid: Vec<String>,
    plurals: Vec<PluralCase>,
    numbers: Vec<NumberCase>,
    lists: Vec<ListCase>,
}

#[derive(Deserialize)]
struct ListCase {
    locale: String,
    #[serde(rename = "type")]
    style: String,
    items: Vec<String>,
    expected: String,
}

#[derive(Deserialize)]
struct PluralCase {
    locale: String,
    value: String,
    category: String,
}

#[derive(Deserialize)]
struct NumberCase {
    locale: String,
    value: f64,
    decimals: usize,
    expected: String,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    locale: String,
    message: String,
    args: BTreeMap<String, String>,
    expected: String,
}

/// The vectors the shell's formatter is held to as well (`locales/tests/format-cases.json`).
#[test]
fn the_shared_format_cases_hold() {
    let cases: Cases =
        serde_json::from_str(include_str!("../../../locales/tests/format-cases.json"))
            .expect("the format cases parse");
    assert!(!cases.cases.is_empty());
    for case in &cases.cases {
        let args: Vec<(&str, &str)> = case
            .args
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        assert_eq!(
            message::format(&case.message, &args, &case.locale),
            case.expected,
            "{}",
            case.name
        );
    }
    for bad in &cases.invalid {
        assert!(validate_message(bad).is_err(), "{bad:?} should be refused");
    }
    assert!(!cases.plurals.is_empty());
    for case in &cases.plurals {
        assert_eq!(
            format!("{:?}", plural_category(&case.locale, &case.value)).to_lowercase(),
            case.category,
            "{} {:?}",
            case.locale,
            case.value
        );
    }
    assert!(!cases.numbers.is_empty());
    for case in &cases.numbers {
        assert_eq!(
            format_number_in(&case.locale, case.value, case.decimals),
            case.expected,
            "{} {}",
            case.locale,
            case.value
        );
    }
    assert!(!cases.lists.is_empty());
    for case in &cases.lists {
        let style = match case.style.as_str() {
            "conjunction" => ListStyle::Conjunction,
            "unit" => ListStyle::Unit,
            other => panic!("no list type {other}"),
        };
        assert_eq!(
            format_list_in(&case.locale, &case.items, style),
            case.expected,
            "{} {} {:?}",
            case.locale,
            case.style,
            case.items
        );
    }
}

/// Every planned language has both list types in the shared vectors.
#[test]
fn the_list_vectors_cover_each_planned_language() {
    let cases: Cases =
        serde_json::from_str(include_str!("../../../locales/tests/format-cases.json"))
            .expect("the format cases parse");
    for locale in ["en", "de", "es", "fr", PSEUDO_LOCALE] {
        for style in ["conjunction", "unit"] {
            assert!(
                cases
                    .lists
                    .iter()
                    .any(|c| c.locale == locale && c.style == style && c.items.len() == 3),
                "{locale} {style}"
            );
        }
    }
}

/// Every language the catalogue plans (RB-110-07) has its six plural vectors.
#[test]
fn the_plural_vectors_cover_each_planned_language() {
    let cases: Cases =
        serde_json::from_str(include_str!("../../../locales/tests/format-cases.json"))
            .expect("the format cases parse");
    for locale in ["en", "de", "es", "fr", PSEUDO_LOCALE] {
        for value in ["0", "1", "1.5", "2", "5", "1000000"] {
            assert!(
                cases
                    .plurals
                    .iter()
                    .any(|c| c.locale == locale && c.value == value),
                "{locale} {value}"
            );
        }
    }
}

/// Plugin locales and the language switch share the global state; one test holds them all so a
/// threaded test run cannot interleave them.
#[test]
fn plugin_texts_are_found_and_the_pseudo_locale_applies() {
    let json = br#"{"plugin": {"demo-lookup": {"panel": {"title": "Demo", "views": "{count, plural, one {# view} other {# views}}"}}}}"#;
    assert_eq!(register_plugin_locale("demo-lookup", "en", json), Ok(2));
    assert_eq!(t("plugin.demo-lookup.panel.title"), "Demo");
    assert_eq!(t!("plugin.demo-lookup.panel.views", count = 1), "1 view");
    assert_eq!(t!("plugin.demo-lookup.panel.views", count = 2), "2 views");
    assert_eq!(
        plugin_texts("demo-lookup").get("plugin.demo-lookup.panel.title"),
        Some(&"Demo".to_owned())
    );
    assert_eq!(
        plugin_text("demo-lookup", "plugin.demo-lookup.panel.title").as_deref(),
        Some("Demo")
    );
    assert_eq!(
        plugin_text("demo-lookup", "plugin.demo-lookup.panel.nope"),
        None
    );
    assert_eq!(plugin_text("other", "plugin.demo-lookup.panel.title"), None);
    assert_eq!(
        t("plugin.demo-lookup.panel.nope"),
        "plugin.demo-lookup.panel.nope"
    );

    assert_eq!(locale(), DEFAULT_LOCALE);
    assert_eq!(available_locales(), ["en"]);
    set_locale(PSEUDO_LOCALE).expect("the pseudo-locale is known");
    assert_eq!(locale(), PSEUDO_LOCALE);
    assert_eq!(t("plugin.demo-lookup.panel.title"), "[D\u{e9}m\u{f3}]");
    assert_eq!(
        format_number(1234.5, 1),
        "1,234.5",
        "the pseudo-locale writes numbers as English does"
    );
    assert_eq!(
        format_list(&["a", "b", "c"], ListStyle::Conjunction),
        "a, b, and c",
        "the pseudo-locale writes lists as English does"
    );
    assert_eq!(
        t_with_in(DEFAULT_LOCALE, "plugin.demo-lookup.panel.title", &[]),
        "Demo",
        "English on request, whatever the UI language"
    );
    assert_eq!(
        format_message_in(
            DEFAULT_LOCALE,
            "{count, plural, one {# view} other {# views}}",
            &[("count", "2")]
        ),
        "2 views"
    );
    assert_eq!(
        t!("plugin.demo-lookup.panel.views", count = 1),
        "[1 v\u{ed}\u{e9}w~]",
        "the pseudo-locale counts as English does"
    );
    assert_eq!(
        t("plugin.demo-lookup.panel.nope"),
        "plugin.demo-lookup.panel.nope",
        "a missing key shows itself, unpadded"
    );
    assert_eq!(
        set_locale("de"),
        Err(I18nError::UnknownLocale("de".to_owned()))
    );
    assert_eq!(locale(), PSEUDO_LOCALE, "a refused switch changes nothing");
    set_locale(DEFAULT_LOCALE).expect("en is known");
    assert_eq!(t("plugin.demo-lookup.panel.title"), "Demo");

    unregister_plugin_locales("demo-lookup");
    assert_eq!(
        t("plugin.demo-lookup.panel.title"),
        "plugin.demo-lookup.panel.title"
    );
    assert!(plugin_texts("demo-lookup").is_empty());
}

#[test]
fn a_plugin_locale_is_checked_before_it_is_kept() {
    assert_eq!(
        register_plugin_locale("demo-refused", "english", b"{}"),
        Err(I18nError::UnknownLocale("english".to_owned()))
    );
    assert!(matches!(
        register_plugin_locale("demo-refused", "en", br#"{"toolbar": {"reload": "X"}}"#),
        Err(I18nError::ForeignKey { .. })
    ));
    assert!(plugin_texts("demo-refused").is_empty());
}
