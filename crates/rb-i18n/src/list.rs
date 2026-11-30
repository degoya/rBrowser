//! Lists as a person reads them in the UI language (RB-110-19): the separators CLDR gives the
//! languages the catalogue plans (`en`, `de`, `es`, `fr`) for a conjunction ("a, b, and c") and
//! a unit list ("a, b, c" in English, "a, b und c" in German); a language without a row and the
//! pseudo-locale write English. The shell's `formatList` (`Intl.ListFormat`,
//! `ui/src/i18n/intl.ts`) writes the same; the vectors `lists` in
//! `locales/tests/format-cases.json` hold both.

use crate::plural::language;

/// The kind of list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListStyle {
    /// "a, b, and c": items that hold together.
    Conjunction,
    /// "a, b, c" in English: a plain enumeration, what a comma join wrote.
    Unit,
}

/// How one language joins the items of a list: two items with `pair`, the last of more with
/// `end`, every other with `", "`.
struct Separators {
    pair: &'static str,
    end: &'static str,
}

fn separators(locale: &str, style: ListStyle) -> Separators {
    let both = |word: &'static str| Separators {
        pair: word,
        end: word,
    };
    match (language(locale).as_str(), style) {
        ("de", ListStyle::Conjunction) => both(" und "),
        ("de", ListStyle::Unit) => Separators {
            pair: ", ",
            end: " und ",
        },
        ("es", _) => both(" y "),
        ("fr", _) => both(" et "),
        (_, ListStyle::Conjunction) => Separators {
            pair: " and ",
            end: ", and ",
        },
        (_, ListStyle::Unit) => both(", "),
    }
}

/// `items` as one list of `style` in `locale`; no item is the empty text.
pub fn format_list_in<S: AsRef<str>>(locale: &str, items: &[S], style: ListStyle) -> String {
    let Some((last, rest)) = items.split_last() else {
        return String::new();
    };
    let last = last.as_ref();
    if rest.is_empty() {
        return last.to_owned();
    }
    let separators = separators(locale, style);
    let joint = if rest.len() == 1 {
        separators.pair
    } else {
        separators.end
    };
    let joint = if joint == " y " && starts_with_i_sound(last) {
        " e "
    } else {
        joint
    };
    let mut out = String::new();
    for (at, item) in rest.iter().enumerate() {
        if at > 0 {
            out.push_str(", ");
        }
        out.push_str(item.as_ref());
    }
    out.push_str(joint);
    out.push_str(last);
    out
}

/// Whether a Spanish `word` starts with the sound of `i`, before which `y` is written `e`
/// (CLDR: `i...`, `hi`, `hi` followed by anything but `a` or `e`; ASCII letters, any case).
fn starts_with_i_sound(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    if lower.starts_with('i') {
        return true;
    }
    match lower.strip_prefix("hi") {
        Some(rest) => !rest.starts_with(['a', 'e']),
        None => false,
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
