//! The automount root of the caller's WSL distribution (RB-100-65): where WSL mounts the Windows
//! drives, `/mnt` unless `[automount] root` of the distribution's `/etc/wsl.conf` says otherwise
//! (`root = /` puts drive `C:` at `/c`), so [`crate::paths::translate`] knows a drive path.
//!
//! The read rule of `rb_wsl::automount` (RB-100-64), kept here so the bridge stays without
//! `rb-wsl`'s watcher and tunnel dependencies; `automount_tests.rs` holds the same table as
//! `rb-wsl`'s. The file is read from Windows through the distribution's share
//! (`\\wsl.localhost\<distro>\etc\wsl.conf`, then `\\wsl$\...`) and is input from the
//! distribution: only the key `root` of `[automount]` is read, at most [`MAX_WSL_CONF`] bytes
//! of it, and a value that is not a plain absolute path of at most [`MAX_ROOT`] bytes leaves
//! `/mnt`. A program started from WSL reads it once per path it translates; a share it cannot
//! reach leaves `/mnt` for that path.

use std::io::Read as _;
use std::path::{Path, PathBuf};

/// WSL's default automount root: drive `C:` is `/mnt/c`.
pub const DEFAULT_MOUNT_ROOT: &str = "/mnt";
/// The most bytes of `wsl.conf` read; a longer file is not read at all.
pub const MAX_WSL_CONF: u64 = 64 * 1024;
/// The longest automount root taken, in bytes.
pub const MAX_ROOT: usize = 256;

/// The automount root of `distro`, read through its share on Windows; `/mnt` elsewhere, for a
/// name that cannot be a distribution, and when the file says nothing usable.
#[must_use]
pub fn mount_root(distro: &str) -> String {
    root_through_shares(distro, read_wsl_conf)
}

/// The automount root from the first of [`conf_paths`] that `read` gives text for; `/mnt`
/// without one, or when that text holds no valid root.
pub fn root_through_shares(distro: &str, read: impl Fn(&Path) -> Option<String>) -> String {
    conf_paths(distro)
        .iter()
        .find_map(|path| read(path.as_path()))
        .as_deref()
        .and_then(root_from_wsl_conf)
        .unwrap_or_else(|| DEFAULT_MOUNT_ROOT.to_owned())
}

/// Where Windows reads the `wsl.conf` of `distro`, in the order tried; none for a name that
/// cannot be a distribution, so nothing outside the shares is read.
#[must_use]
pub fn conf_paths(distro: &str) -> Vec<PathBuf> {
    if !crate::paths::valid_distro(distro) {
        return Vec::new();
    }
    ["wsl.localhost", "wsl$"]
        .iter()
        .map(|host| PathBuf::from(format!(r"\\{host}\{distro}\etc\wsl.conf")))
        .collect()
}

/// The file at `path` through [`read_capped`] - on Windows only, where the shares are.
fn read_wsl_conf(path: &Path) -> Option<String> {
    if cfg!(windows) {
        read_capped(path)
    } else {
        None
    }
}

/// At most [`MAX_WSL_CONF`] bytes of the file at `path` as text (UTF-8, invalid sequences
/// replaced); `None` when it is missing, cannot be read or is longer.
#[must_use]
pub fn read_capped(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_WSL_CONF + 1).read_to_end(&mut bytes).ok()?;
    u64::try_from(bytes.len())
        .is_ok_and(|len| len <= MAX_WSL_CONF)
        .then(|| String::from_utf8_lossy(&bytes).into_owned())
}

/// The automount root `[automount] root` of the `wsl.conf` text `text`, normalized (`/win/` is
/// `/win`); `None` without the section or the key, or when the value is refused. Sections and
/// keys ignore case, a line starting with `#` or `;` is a comment, as is the rest of a line after
/// a header or an unquoted value; a value may be in `"` or `'`. The last value taken counts.
#[must_use]
pub fn root_from_wsl_conf(text: &str) -> Option<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut section = String::new();
    let mut root = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        let header = line.split(['#', ';']).next().unwrap_or_default().trim_end();
        if let Some(name) = header.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.trim().to_ascii_lowercase();
            continue;
        }
        if section != "automount" {
            continue;
        }
        let Some((key, raw)) = line.split_once('=') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("root")
            && let Some(valid) = value(raw).and_then(valid_root)
        {
            root = Some(valid);
        }
    }
    root
}

/// The value after `=`: the text in quotes, else the text up to a comment, trimmed; `None` for
/// an unbalanced quote or text after the closing one.
fn value(raw: &str) -> Option<&str> {
    let raw = raw.trim_start();
    let Some(quote) = raw.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
        return Some(raw.split(['#', ';']).next().unwrap_or_default().trim_end());
    };
    let (inner, after) = raw.strip_prefix(quote)?.split_once(quote)?;
    let after = after.trim_start();
    (after.is_empty() || after.starts_with(['#', ';'])).then_some(inner)
}

/// `value` as an automount root: an absolute Linux path of at most [`MAX_ROOT`] bytes, without
/// `..`, backslash or control characters, `/` separated without empty or `.` names.
fn valid_root(value: &str) -> Option<String> {
    if !value.starts_with('/')
        || value.len() > MAX_ROOT
        || value.contains('\\')
        || value.chars().any(char::is_control)
    {
        return None;
    }
    let mut names = Vec::new();
    for name in value.split('/') {
        match name {
            "" | "." => {}
            ".." => return None,
            name => names.push(name),
        }
    }
    Some(format!("/{}", names.join("/")))
}

#[cfg(test)]
#[path = "automount_tests.rs"]
mod tests;
