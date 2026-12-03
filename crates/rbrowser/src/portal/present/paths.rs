//! The paths a viewer may load (RB-096-05): `portal.presentation.allowPaths` - empty, the shown
//! environment's start page and everything below it - without `portal.presentation.denyPaths`.
//! A refused path answers 404 from the portal itself and never reaches the dev server.
//!
//! Every path is read in one normal form before it is compared: percent-decoded, ASCII lower
//! case, empty segments folded. A path that a server could read as another file is refused
//! outright: an encoded slash or backslash, a backslash, a NUL or another control character,
//! a `.` or `..` segment (a browser resolves those before it sends a request; also `..;`, which a
//! servlet container reads as `..`), an 8.3 short name (`GIT~1`, which a Windows dev server may
//! read as `.git`), bytes that are no UTF-8. A segment is compared without its `;` parameters,
//! which a servlet container drops (`/admin;jsessionid=1` is `/admin` to a deny rule;
//! RB-090-06). An allowed path covers its segments (`/shop` allows `/shop/cart`, not
//! `/shopping`); a denied path is a plain prefix (`/.env` denies `/.env.local` too). A denied path whose first segment begins
//! with `.` or `__` names a marker - a dot file or folder, a dev server's editor launch - and is a
//! plain prefix at every segment, not only from the root: `/sub/.git` is as secret as `/.git`, and
//! a dev server under a base answers its editor launch below it. Inside a segment a marker matches
//! nothing (`/a/b.env` stays shown). `/@fs/` is no marker but a path from the root: under a base
//! Vite serves the app's own modules from `<base>/@fs/` (Nuxt's `/_nuxt/@fs/.../entry.js`), and
//! what it reads there is bounded by its own `server.fs.allow`.

use rb_util::url::origin_of;

use crate::portal::origins::device_path;

/// What a presentation lets a viewer load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathRules {
    allow: Vec<String>,
    deny: Vec<String>,
}

impl PathRules {
    /// The rules of `allow` (empty: `base`, the start page's path) and `deny`; a rule that is no
    /// path (no leading `/`, a refused form) is dropped.
    #[must_use]
    pub fn new(base: &str, allow: &[String], deny: &[String]) -> Self {
        let read = |rules: &[String]| -> Vec<String> {
            rules
                .iter()
                .filter_map(|rule| normalize(rule.trim()))
                .collect()
        };
        let mut allowed = read(allow);
        if allowed.is_empty() {
            allowed = normalize(base).into_iter().collect();
        }
        Self {
            allow: allowed,
            deny: read(deny),
        }
    }

    /// Whether a viewer may load `path` (a request's path, without its query).
    #[must_use]
    pub fn allows(&self, path: &str) -> bool {
        let Some(path) = normalize(path) else {
            return false;
        };
        let denied = self.deny.iter().any(|rule| denies(rule, &path));
        let allowed = self
            .allow
            .iter()
            .any(|rule| rule == "/" || path == *rule || path.starts_with(&format!("{rule}/")));
        allowed && !denied
    }
}

/// Whether the normalized deny `rule` covers the normalized `path`: a marker rule at any segment,
/// any other from the root.
fn denies(rule: &str, path: &str) -> bool {
    if !is_marker(rule) {
        return path.starts_with(rule);
    }
    path.match_indices('/')
        .any(|(index, _)| path.get(index..).is_some_and(|rest| rest.starts_with(rule)))
}

/// Whether a normalized rule names a marker: its first segment begins with `.` or `__`, the names
/// of dot files and of dev servers' own endpoints, which no site route uses.
fn is_marker(rule: &str) -> bool {
    rule.strip_prefix('/')
        .is_some_and(|name| name.starts_with('.') || name.starts_with("__"))
}

/// `path` in the normal form of the module, without a trailing slash (`/` stays `/`); `None`
/// for a form that is refused (a short-name segment among them).
#[must_use]
pub fn normalize(path: &str) -> Option<String> {
    if !path.starts_with('/') {
        return None;
    }
    let decoded = percent_decode(path)?;
    if decoded.chars().any(|c| c == '\\' || c.is_control()) {
        return None;
    }
    let mut segments = Vec::new();
    for segment in decoded.split('/') {
        // A servlet container drops a segment's `;` parameters (`/admin;jsessionid=1` is
        // `/admin`, `/x/..;/admin` is `/admin`): a segment is compared without them, and one
        // that is `.` or `..` without them is refused (RB-090-06). The request goes on as sent.
        let bare = segment.split(';').next().unwrap_or(segment);
        match bare {
            "" => {}
            "." | ".." => return None,
            other if rb_util::win_name::is_short_name(other) => return None,
            other => segments.push(other.to_ascii_lowercase()),
        }
    }
    Some(format!("/{}", segments.join("/")))
}

/// `text` percent-decoded; `None` for an encoded `/`, `\` or NUL, a broken escape, or bytes that
/// are no UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        if byte != b'%' {
            out.push(byte);
            index += 1;
            continue;
        }
        let high = hex_value(*bytes.get(index + 1)?)?;
        let low = hex_value(*bytes.get(index + 2)?)?;
        let decoded = high * 16 + low;
        if matches!(decoded, b'/' | b'\\' | 0) {
            return None;
        }
        out.push(decoded);
        index += 3;
    }
    String::from_utf8(out).ok()
}

fn hex_value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}

/// The start page's path: that of the environment whose origin the page is on (`/shop/` of
/// `http://localhost:5173/shop/`), without query and fragment; `/` without one.
#[must_use]
pub fn base_path<'a>(
    environments: impl IntoIterator<Item = &'a str>,
    page: Option<&str>,
) -> String {
    let Some(origin) = page.and_then(origin_of) else {
        return "/".to_owned();
    };
    environments
        .into_iter()
        .find(|url| origin_of(url).as_deref() == Some(origin.as_str()))
        .and_then(device_path)
        .map(|path| {
            path.split(['?', '#'])
                .next()
                .filter(|path| !path.is_empty())
                .unwrap_or("/")
                .to_owned()
        })
        .unwrap_or_else(|| "/".to_owned())
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
