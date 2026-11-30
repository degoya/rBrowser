//! The message format of the catalogue, shared with the Vue shell (`docs/i18n.md`): text with
//! named placeholders `{name}` and ICU plurals `{name, plural, =0 {...} one {...} other {...}}`,
//! where `#` inside a branch is the argument's value. There is no quoting: a literal `{` or `}`
//! cannot be written, and an apostrophe is just an apostrophe. A message that does not parse is
//! shown as written (the lint and the catalogue loader refuse it long before).

use crate::{PSEUDO_LOCALE, plural, pseudo};

/// The CLDR plural categories a branch may name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "zero" => Self::Zero,
            "one" => Self::One,
            "two" => Self::Two,
            "few" => Self::Few,
            "many" => Self::Many,
            "other" => Self::Other,
            _ => return None,
        })
    }
}

/// How the literal text of a message is written: as it is, or pseudo-localized (`en-XA`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    Plain,
    Pseudo,
}

/// The style of the literal text and the locale whose plural rule picks a branch.
#[derive(Clone, Copy)]
struct Rendering<'l> {
    style: Style,
    locale: &'l str,
}

#[derive(Debug)]
enum Part<'a> {
    Text(&'a str),
    /// `#` inside a plural branch.
    Hash,
    Arg {
        name: &'a str,
        source: &'a str,
    },
    Plural {
        name: &'a str,
        source: &'a str,
        branches: Vec<(Selector, Vec<Part<'a>>)>,
    },
}

#[derive(Debug, PartialEq)]
enum Selector {
    Exact(u64),
    Category(PluralCategory),
}

/// The plural category of `value` (the argument as text) in `locale`: CLDR's rule for `en`,
/// `de`, `es` and `fr` (`crate::plural`), English for any other language and the pseudo-locale.
/// The visible fraction digits count (`1.0` is `other` in English). The shell's
/// `Intl.PluralRules` gives the same categories.
pub fn plural_category(locale: &str, value: &str) -> PluralCategory {
    plural::category(locale, value)
}

/// Whether `message` is well-formed; the reason when it is not.
pub fn validate(message: &str) -> Result<(), String> {
    parse(message).map(|_| ())
}

/// `message` with its placeholders and plurals filled from `args`, in `locale` (its plural rule;
/// `en-XA` also pseudo-localizes). A missing argument keeps its placeholder as written; a message
/// that does not parse is returned as it is.
pub(crate) fn format(message: &str, args: &[(&str, &str)], locale: &str) -> String {
    let Ok(parts) = parse(message) else {
        return message.to_owned();
    };
    let style = if locale == PSEUDO_LOCALE {
        Style::Pseudo
    } else {
        Style::Plain
    };
    let mut out = String::with_capacity(message.len());
    render(&parts, args, Rendering { style, locale }, None, &mut out);
    match style {
        Style::Plain => out,
        Style::Pseudo => pseudo::pad(&out),
    }
}

fn argument<'a>(args: &[(&str, &'a str)], name: &str) -> Option<&'a str> {
    args.iter()
        .find(|(arg, _)| *arg == name)
        .map(|(_, value)| *value)
}

fn render(
    parts: &[Part<'_>],
    args: &[(&str, &str)],
    how: Rendering<'_>,
    hash: Option<&str>,
    out: &mut String,
) {
    for part in parts {
        match part {
            Part::Text(text) => match how.style {
                Style::Plain => out.push_str(text),
                Style::Pseudo => pseudo::accent(text, out),
            },
            Part::Hash => match hash {
                Some(value) => out.push_str(&hash_text(value, how.locale)),
                None => out.push('#'),
            },
            Part::Arg { name, source } => out.push_str(argument(args, name).unwrap_or(source)),
            Part::Plural {
                name,
                source,
                branches,
            } => match argument(args, name) {
                Some(value) => {
                    if let Some(branch) = select(branches, value, how.locale) {
                        render(branch, args, how, Some(value), out);
                    }
                }
                None => out.push_str(source),
            },
        }
    }
}

/// A plural's `#`: the argument as `locale` writes the number (`1,234`, `1.234`), its visible
/// fraction digits kept; anything but a decimal number (`-?digits[.digits]`) as given. The
/// shell's `hashText` (`ui/src/i18n/format.ts`) writes the same.
fn hash_text(value: &str, locale: &str) -> String {
    let trimmed = value.trim();
    let unsigned = trimmed.strip_prefix('-').unwrap_or(trimmed);
    let (integer, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let decimal = digits(integer) && (!unsigned.contains('.') || digits(fraction));
    match trimmed.parse::<f64>() {
        Ok(number) if decimal => crate::number::format_number_in(locale, number, fraction.len()),
        _ => value.to_owned(),
    }
}

/// The branch for `value`: an exact `=n` first, then its category in `locale`, then `other`.
fn select<'p, 'a>(
    branches: &'p [(Selector, Vec<Part<'a>>)],
    value: &str,
    locale: &str,
) -> Option<&'p [Part<'a>]> {
    let number = value.trim().parse::<f64>().ok();
    let exact = branches.iter().find(|(selector, _)| match selector {
        Selector::Exact(n) => number == Some(*n as f64),
        Selector::Category(_) => false,
    });
    let category = plural_category(locale, value);
    let by = |wanted: PluralCategory| {
        branches
            .iter()
            .find(|(selector, _)| *selector == Selector::Category(wanted))
    };
    exact
        .or_else(|| by(category))
        .or_else(|| by(PluralCategory::Other))
        .map(|(_, parts)| parts.as_slice())
}

fn parse(message: &str) -> Result<Vec<Part<'_>>, String> {
    let mut parser = Parser {
        src: message,
        pos: 0,
    };
    parser.message(false)
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(|b| b.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, wanted: u8) -> Result<(), String> {
        if self.peek() == Some(wanted) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!(
                "expected `{}` at byte {}",
                wanted as char, self.pos
            ))
        }
    }

    /// `[A-Za-z_][A-Za-z0-9_]*`, or an error naming `what`.
    fn identifier(&mut self, what: &str) -> Result<&'a str, String> {
        let start = self.pos;
        if self
            .peek()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        {
            while self
                .peek()
                .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                self.pos += 1;
            }
            Ok(&self.src[start..self.pos])
        } else {
            Err(format!("expected {what} at byte {start}"))
        }
    }

    /// A message up to its end, or - inside a plural branch - up to the `}` that closes it.
    fn message(&mut self, in_branch: bool) -> Result<Vec<Part<'a>>, String> {
        let mut parts = Vec::new();
        loop {
            match self.peek() {
                None if in_branch => return Err("a plural branch is not closed".to_owned()),
                None => return Ok(parts),
                Some(b'}') if in_branch => return Ok(parts),
                Some(b'}') => return Err(format!("unmatched `}}` at byte {}", self.pos)),
                Some(b'{') => parts.push(self.argument()?),
                Some(b'#') if in_branch => {
                    self.pos += 1;
                    parts.push(Part::Hash);
                }
                Some(_) => {
                    let start = self.pos;
                    while self
                        .peek()
                        .is_some_and(|b| b != b'{' && b != b'}' && !(in_branch && b == b'#'))
                    {
                        self.pos += 1;
                    }
                    parts.push(Part::Text(&self.src[start..self.pos]));
                }
            }
        }
    }

    /// `{name}` or `{name, plural, <branches>}`, the cursor on its `{`.
    fn argument(&mut self) -> Result<Part<'a>, String> {
        let start = self.pos;
        self.pos += 1;
        self.skip_space();
        let name = self.identifier("an argument name")?;
        self.skip_space();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            let source = &self.src[start..self.pos];
            return Ok(Part::Arg { name, source });
        }
        self.expect(b',')?;
        self.skip_space();
        let kind = self.identifier("`plural`")?;
        if kind != "plural" {
            return Err(format!("`{kind}` is not supported, only `plural`"));
        }
        self.skip_space();
        self.expect(b',')?;
        let branches = self.branches()?;
        let source = &self.src[start..self.pos];
        Ok(Part::Plural {
            name,
            source,
            branches,
        })
    }

    /// The branches of a plural up to and including its closing `}`.
    fn branches(&mut self) -> Result<Vec<(Selector, Vec<Part<'a>>)>, String> {
        let mut branches: Vec<(Selector, Vec<Part<'a>>)> = Vec::new();
        loop {
            self.skip_space();
            match self.peek() {
                None => return Err("a plural is not closed".to_owned()),
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => {}
            }
            let selector = self.selector()?;
            if branches.iter().any(|(seen, _)| *seen == selector) {
                return Err(format!("a plural names {selector:?} twice"));
            }
            self.skip_space();
            self.expect(b'{')?;
            let parts = self.message(true)?;
            self.expect(b'}')?;
            branches.push((selector, parts));
        }
        if branches
            .iter()
            .any(|(selector, _)| *selector == Selector::Category(PluralCategory::Other))
        {
            Ok(branches)
        } else {
            Err("a plural needs an `other` branch".to_owned())
        }
    }

    fn selector(&mut self) -> Result<Selector, String> {
        if self.peek() == Some(b'=') {
            self.pos += 1;
            let start = self.pos;
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
            return self.src[start..self.pos]
                .parse()
                .map(Selector::Exact)
                .map_err(|_| format!("expected a number after `=` at byte {start}"));
        }
        let name = self.identifier("a plural category")?;
        PluralCategory::from_name(name)
            .map(Selector::Category)
            .ok_or_else(|| format!("`{name}` is no plural category"))
    }
}

#[cfg(test)]
#[path = "message_tests.rs"]
mod tests;
