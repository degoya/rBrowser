//! The CLDR plural rules of the languages the catalogue plans (`en`, `de`, `es`, `fr`;
//! RB-110-07), a hand-written table instead of the ICU data: four rules need no dependency. The
//! shell gets the same categories from `Intl.PluralRules` (`ui/src/i18n/format.ts`), and
//! `locales/tests/format-cases.json` holds both to one set of vectors. A language without a row
//! follows English; adding a language means adding its row and its vectors.
//!
//! The value is the argument as text: `-?digits(.digits)?`, so the visible fraction digits count
//! (CLDR's operand `v`: `1.0` is `other` in English). Anything else - an exponent, a word, an
//! empty string - is `other`. The compact exponent `e` is always 0 here.

use crate::message::PluralCategory;

/// The CLDR operands of a decimal number written as text, without its sign.
struct Operands {
    /// The integer part is 0.
    i_zero: bool,
    /// The integer part is 1.
    i_one: bool,
    /// The integer part modulo 1 000 000 (from its last six digits, so any length works).
    i_mod_million: u32,
    /// The number of visible fraction digits.
    v: usize,
    /// Every visible fraction digit is 0 (`n` is an integer).
    f_zero: bool,
}

impl Operands {
    fn of(value: &str) -> Option<Self> {
        let digits = value.trim();
        let digits = digits.strip_prefix('-').unwrap_or(digits);
        let (integer, fraction) = match digits.split_once('.') {
            Some((integer, fraction)) => (integer, Some(fraction)),
            None => (digits, None),
        };
        let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !all_digits(integer) || fraction.is_some_and(|f| !all_digits(f)) {
            return None;
        }
        let fraction = fraction.unwrap_or("");
        let significant = integer.trim_start_matches('0');
        let tail = &significant[significant.len().saturating_sub(6)..];
        Some(Self {
            i_zero: significant.is_empty(),
            i_one: significant == "1",
            i_mod_million: tail.parse().unwrap_or(0),
            v: fraction.len(),
            f_zero: fraction.bytes().all(|b| b == b'0'),
        })
    }

    /// `e = 0 and i != 0 and i % 1000000 = 0 and v = 0` - the `many` of French and Spanish.
    fn whole_millions(&self) -> bool {
        !self.i_zero && self.i_mod_million == 0 && self.v == 0
    }
}

/// The language subtag of `locale` in lower case (`fr-CA` -> `fr`, `en-XA` -> `en`).
pub(crate) fn language(locale: &str) -> String {
    locale
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// The plural category of `value` (the argument as text) in `locale`.
pub fn category(locale: &str, value: &str) -> PluralCategory {
    let Some(n) = Operands::of(value) else {
        return PluralCategory::Other;
    };
    let language = language(locale);
    let one = match language.as_str() {
        // one: n = 1
        "es" => n.i_one && n.f_zero,
        // one: i = 0,1
        "fr" => n.i_zero || n.i_one,
        // one: i = 1 and v = 0 (en, de, and every language without a row)
        _ => n.i_one && n.v == 0,
    };
    let many = matches!(language.as_str(), "es" | "fr") && n.whole_millions();
    if one {
        PluralCategory::One
    } else if many {
        PluralCategory::Many
    } else {
        PluralCategory::Other
    }
}

#[cfg(test)]
#[path = "plural_tests.rs"]
mod tests;
