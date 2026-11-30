use super::*;

/// The narrow no-break space French groups thousands with.
const NNBSP: &str = "\u{202f}";

#[test]
fn english_groups_by_comma_with_a_decimal_point() {
    assert_eq!(format_number_in("en", 1234.5, 2), "1,234.50");
    assert_eq!(format_number_in("en", 12345.678, 2), "12,345.68");
    assert_eq!(format_number_in("en", 1_000_000.0, 0), "1,000,000");
    assert_eq!(format_number_in("en", 999.0, 0), "999");
    assert_eq!(format_number_in("en", 0.05, 2), "0.05");
}

#[test]
fn german_swaps_the_separators() {
    assert_eq!(format_number_in("de", 1234.5, 2), "1.234,50");
    assert_eq!(format_number_in("de-AT", 1_000_000.0, 0), "1.000.000");
    assert_eq!(format_number_in("de", -0.5, 2), "-0,50");
}

#[test]
fn spanish_groups_only_from_five_digits() {
    assert_eq!(format_number_in("es", 1234.0, 0), "1234");
    assert_eq!(format_number_in("es", 1234.5, 2), "1234,50");
    assert_eq!(format_number_in("es", 12345.678, 2), "12.345,68");
}

#[test]
fn french_groups_by_a_narrow_no_break_space() {
    assert_eq!(format_number_in("fr", 1234.5, 2), format!("1{NNBSP}234,50"));
    assert_eq!(
        format_number_in("fr", 1_000_000.0, 0),
        format!("1{NNBSP}000{NNBSP}000")
    );
}

#[test]
fn the_pseudo_locale_and_an_unknown_language_follow_english() {
    assert_eq!(format_number_in("en-XA", 1234.5, 1), "1,234.5");
    assert_eq!(format_number_in("xx", 1234.5, 1), "1,234.5");
}

#[test]
fn a_value_that_is_no_number_is_written_as_rust_writes_it() {
    assert_eq!(format_number_in("de", f64::NAN, 2), "NaN");
    assert_eq!(format_number_in("de", f64::INFINITY, 2), "inf");
    assert_eq!(format_number_in("de", f64::NEG_INFINITY, 0), "-inf");
}

/// A tie rounds away from zero, as `Intl.NumberFormat` does, not to even (RB-110-19).
#[test]
fn a_tie_rounds_away_from_zero() {
    assert_eq!(format_number_in("en", 0.125, 2), "0.13");
    assert_eq!(format_number_in("en", 1.125, 2), "1.13");
    assert_eq!(format_number_in("en", -1.125, 2), "-1.13");
    assert_eq!(format_number_in("en", 2.5, 0), "3");
}
