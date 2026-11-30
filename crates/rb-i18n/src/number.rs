//! Numbers as a person reads them in the UI language: the decimal separator, the grouping
//! separator and CLDR's minimum grouping digits of the languages the catalogue plans (`en`,
//! `de`, `es`, `fr`); a language without a row and the pseudo-locale write English. The shell's
//! `formatNumber` (`Intl.NumberFormat`, `ui/src/i18n/intl.ts`) writes the same; the vectors in
//! `locales/tests/format-cases.json` hold both.

use crate::plural::language;

/// How one language writes a number.
struct Symbols {
    decimal: char,
    group: &'static str,
    /// The integer part is grouped only from `3 + min_grouping` digits on (Spanish: 2, so
    /// `1234` but `12.345`).
    min_grouping: usize,
}

const ENGLISH: Symbols = Symbols {
    decimal: '.',
    group: ",",
    min_grouping: 1,
};

fn symbols(locale: &str) -> Symbols {
    match language(locale).as_str() {
        "de" => Symbols {
            decimal: ',',
            group: ".",
            min_grouping: 1,
        },
        "es" => Symbols {
            decimal: ',',
            group: ".",
            min_grouping: 2,
        },
        "fr" => Symbols {
            decimal: ',',
            // The narrow no-break space CLDR gives French.
            group: "\u{202f}",
            min_grouping: 1,
        },
        _ => ENGLISH,
    }
}

/// `value` rounded to `decimals` fraction digits - a tie away from zero, as `Intl.NumberFormat`
/// rounds (`0.125` -> `0.13`), not to even as `format!` does - and written in `locale`. A value
/// that is no number (`NaN`, an infinity) is written as Rust writes it.
pub fn format_number_in(locale: &str, value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    let symbols = symbols(locale);
    let rounded = round_half_away(value, decimals);
    let plain = format!("{rounded:.decimals$}");
    let (sign, unsigned) = match plain.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", plain.as_str()),
    };
    let (integer, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let mut out = String::with_capacity(plain.len() + integer.len());
    out.push_str(sign);
    if integer.len() >= 3 + symbols.min_grouping {
        for (at, digit) in integer.chars().enumerate() {
            if at > 0 && (integer.len() - at).is_multiple_of(3) {
                out.push_str(symbols.group);
            }
            out.push(digit);
        }
    } else {
        out.push_str(integer);
    }
    if !fraction.is_empty() {
        out.push(symbols.decimal);
        out.push_str(fraction);
    }
    out
}

/// `value` rounded to `decimals` fraction digits, a tie away from zero; unchanged where scaling
/// leaves the finite range or `decimals` is beyond what an `f64` holds.
fn round_half_away(value: f64, decimals: usize) -> f64 {
    let Ok(exponent) = i32::try_from(decimals) else {
        return value;
    };
    let scale = 10f64.powi(exponent);
    let scaled = value * scale;
    if decimals > 15 || !scaled.is_finite() {
        return value;
    }
    scaled.round() / scale
}

#[cfg(test)]
#[path = "number_tests.rs"]
mod tests;
