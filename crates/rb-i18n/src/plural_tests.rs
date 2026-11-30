use super::*;

fn of(locale: &str, value: &str) -> PluralCategory {
    category(locale, value)
}

#[test]
fn english_and_german_have_one_for_the_integer_one_only() {
    for locale in ["en", "en-US", "de", "de-AT", "en-XA"] {
        assert_eq!(of(locale, "1"), PluralCategory::One, "{locale}");
        assert_eq!(of(locale, " 1 "), PluralCategory::One, "{locale}");
        assert_eq!(of(locale, "-1"), PluralCategory::One, "{locale}");
        assert_eq!(of(locale, "01"), PluralCategory::One, "{locale}");
        for other in ["0", "2", "1.0", "1.5", "", "x", "11", "1e0", "1."] {
            assert_eq!(
                of(locale, other),
                PluralCategory::Other,
                "{locale} {other:?}"
            );
        }
    }
}

#[test]
fn french_has_one_for_zero_and_one_with_any_fraction() {
    for one in ["0", "1", "1.5", "0.5", "1.0", "-1", "00"] {
        assert_eq!(of("fr", one), PluralCategory::One, "{one:?}");
    }
    assert_eq!(of("fr", "2"), PluralCategory::Other);
    assert_eq!(of("fr-CA", "5"), PluralCategory::Other);
}

#[test]
fn spanish_has_one_for_the_number_one() {
    assert_eq!(of("es", "1"), PluralCategory::One);
    assert_eq!(of("es", "1.0"), PluralCategory::One);
    assert_eq!(of("es", "1.00"), PluralCategory::One);
    for other in ["0", "1.5", "2", "5", "0.1"] {
        assert_eq!(of("es", other), PluralCategory::Other, "{other:?}");
    }
}

#[test]
fn french_and_spanish_have_many_for_whole_millions() {
    for locale in ["fr", "es"] {
        for many in [
            "1000000",
            "2000000",
            "1000000000",
            "123000000000000000000000000",
        ] {
            assert_eq!(of(locale, many), PluralCategory::Many, "{locale} {many}");
        }
        for other in ["1000001", "999999", "1000000.0", "100000"] {
            assert_eq!(of(locale, other), PluralCategory::Other, "{locale} {other}");
        }
    }
    assert_eq!(of("en", "1000000"), PluralCategory::Other);
    assert_eq!(of("de", "1000000"), PluralCategory::Other);
}

#[test]
fn an_unknown_language_follows_english() {
    assert_eq!(of("xx", "1"), PluralCategory::One);
    assert_eq!(of("xx", "0"), PluralCategory::Other);
    assert_eq!(of("", "1"), PluralCategory::One);
}

#[test]
fn the_language_is_the_first_subtag_in_any_case() {
    assert_eq!(language("fr-CA"), "fr");
    assert_eq!(language("ES_mx"), "es");
    assert_eq!(language("en-XA"), "en");
    assert_eq!(language("de"), "de");
}
