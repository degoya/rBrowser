//! A path segment as Windows reads it (the review of 0.9.6): case folded, trailing dots and
//! spaces dropped (`.git.` and `.GIT ` are `.git`), and whether it is an 8.3 short name
//! (`GIT~1` may be `.git`, `RBROWS~1` `.rbrowser`). A guard that compares names to keep a folder
//! out compares [`folded`] forms and refuses a [`is_short_name`] segment, on every platform: a
//! project folder may be shared with Windows.
//!
//! The one rule for each name a boundary checks (RB-100-37): a Windows device name
//! ([`is_device_name`]), a file name a folder takes as it is ([`valid_file_name`]) and a WSL
//! distribution's name ([`valid_distro`]).

/// The longest file name [`valid_file_name`] takes, in bytes (all ASCII).
pub const MAX_FILE_NAME: usize = 96;
/// The longest distribution name [`valid_distro`] takes: WSL's own limit.
pub const MAX_DISTRO: usize = 64;

/// The device names Windows reserves besides the numbered ports, lower case.
const DEVICE_NAMES: &[&str] = &["con", "prn", "aux", "nul", "conin$", "conout$"];
/// The numbered ports: `com` and `lpt`, then one of [`PORT_NUMBERS`].
const PORTS: &[&str] = &["com", "lpt"];
/// A port's number: a digit `0` to `9`, or the superscript one, two or three Windows also
/// reserves (security review RB-110-13).
const PORT_NUMBERS: &[char] = &[
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '\u{b9}', '\u{b2}', '\u{b3}',
];

/// `segment` as Windows compares it: trailing dots and spaces dropped, ASCII lower case. A
/// segment of dots and spaces only folds to `""`.
#[must_use]
pub fn folded(segment: &str) -> String {
    segment.trim_end_matches(['.', ' ']).to_ascii_lowercase()
}

/// Whether `segment` may be an 8.3 short name: a `~` followed by a digit.
#[must_use]
pub fn is_short_name(segment: &str) -> bool {
    segment
        .split('~')
        .skip(1)
        .any(|after| after.starts_with(|c: char| c.is_ascii_digit()))
}

/// Whether Windows opens a device, not a file, for `name`: its stem (up to the first dot, the
/// spaces at its end dropped) is `CON`, `PRN`, `AUX`, `NUL`, `CONIN$`, `CONOUT$`, `COM0` to
/// `COM9` or `LPT0` to `LPT9` (or a superscript `1`, `2`, `3`), in any case - `nul.spec.ts`
/// and `CON .txt` included.
#[must_use]
pub fn is_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end_matches(' ').to_ascii_lowercase();
    DEVICE_NAMES.contains(&stem.as_str())
        || PORTS.iter().any(|port| {
            stem.strip_prefix(*port).is_some_and(|number| {
                let mut chars = number.chars();
                chars.next().is_some_and(|c| PORT_NUMBERS.contains(&c)) && chars.next().is_none()
            })
        })
}

/// Whether `name` is a file name of one segment that every platform writes as it is: 1 to
/// [`MAX_FILE_NAME`] characters of `[A-Za-z0-9._-]`, neither starting nor ending with a dot,
/// and no Windows device ([`is_device_name`]). No folder, no `..`, no drive, nothing Windows
/// would change or read as a short name.
#[must_use]
pub fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_FILE_NAME
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && !is_device_name(name)
}

/// Whether `name` can be a WSL distribution - the name `wsl.exe -d` takes and the share
/// `\\wsl.localhost\<name>` shows: 1 to [`MAX_DISTRO`] characters of ASCII letters, digits,
/// `.`, `_` and `-`, not dots only. WSL itself accepts no other name.
#[must_use]
pub fn valid_distro(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_DISTRO
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && name.chars().any(|c| c != '.')
}

#[cfg(test)]
#[path = "win_name_tests.rs"]
mod tests;
