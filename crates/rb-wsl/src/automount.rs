//! The automount root of a distribution (RB-100-64): where WSL mounts the Windows drives, `/mnt`
//! unless `[automount] root` of the distribution's `/etc/wsl.conf` says otherwise (`root = /`
//! puts drive `C:` at `/c`). Every [`Translator`] the app builds comes from [`translator`], so a
//! Windows path into the distribution (the helper beside `rbrowser.exe`, `wsl.helperPath`) is
//! under the root the distribution really uses.
//!
//! The file is read from Windows through the distribution's share
//! (`\\wsl.localhost\<distro>\etc\wsl.conf`, `\\wsl$\...` on older builds), not through the
//! helper: the helper is found by this very root. It is read once per distribution and app run
//! ([`MountRoots`]) - WSL itself takes a changed `wsl.conf` only after `wsl --shutdown` - and a
//! distribution that could not be reached is asked again at the next start. `wsl.conf` is input
//! from the distribution: only the key `root` of `[automount]` is read, at most
//! [`MAX_WSL_CONF`] bytes of it, and a value that is not a plain absolute path of at most
//! [`MAX_ROOT`] bytes leaves `/mnt`.

use std::collections::HashMap;
use std::io::Read as _;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

use crate::path::{
    DEFAULT_MOUNT_ROOT, PathError, Translator, UncHost, normalize_linux, unc_path, valid_distro,
};

/// The file inside the distribution.
pub const WSL_CONF: &str = "/etc/wsl.conf";
/// The most bytes of `wsl.conf` read; a longer file is not read at all.
pub const MAX_WSL_CONF: u64 = 64 * 1024;
/// The longest automount root taken, in bytes.
pub const MAX_ROOT: usize = 256;

/// What reading a distribution's `wsl.conf` gave.
#[derive(Debug, PartialEq, Eq)]
pub enum ConfRead {
    /// The file's text.
    Text(String),
    /// No such file (or one too long to read): WSL's default holds, for good.
    Missing,
    /// The file could not be read now (the share is not up): the default for this time only.
    Unavailable,
}

/// The automount roots read, one per distribution (names ignoring case).
#[derive(Debug, Default)]
pub struct MountRoots {
    roots: Mutex<HashMap<String, String>>,
}

impl MountRoots {
    /// The automount root of `distro`: kept from an earlier call, else read with `read` (given
    /// the distribution's name) and kept unless it was [`ConfRead::Unavailable`].
    pub fn root(&self, distro: &str, read: impl FnOnce(&str) -> ConfRead) -> String {
        let key = distro.to_ascii_lowercase();
        if let Some(root) = rb_util::lock(&self.roots).get(&key) {
            return root.clone();
        }
        // Read without the lock: a slow share holds up no other distribution.
        let root = match read(distro) {
            ConfRead::Text(text) => root_from_wsl_conf(&text),
            ConfRead::Missing => None,
            ConfRead::Unavailable => return DEFAULT_MOUNT_ROOT.to_owned(),
        }
        .unwrap_or_else(|| DEFAULT_MOUNT_ROOT.to_owned());
        rb_util::lock(&self.roots).insert(key, root.clone());
        root
    }

    /// The translator for `distro` under its automount root ([`Self::root`]).
    ///
    /// # Errors
    ///
    /// [`PathError::InvalidDistro`] when `distro` cannot be a share name; nothing is read then.
    pub fn translator(
        &self,
        distro: &str,
        read: impl FnOnce(&str) -> ConfRead,
    ) -> Result<Translator, PathError> {
        let translator = Translator::new(distro)?;
        Ok(translator.with_mount_root(&self.root(distro, read)))
    }
}

/// The roots of this app run.
static ROOTS: LazyLock<MountRoots> = LazyLock::new(MountRoots::default);

/// The translator for `distro` under the automount root of its `wsl.conf`, read on the first
/// call for the distribution. It may wait for the share (a stopped distribution boots), so it
/// runs off the UI thread and off the async workers.
///
/// # Errors
///
/// [`PathError::InvalidDistro`] when `distro` cannot be a share name.
pub fn translator(distro: &str) -> Result<Translator, PathError> {
    ROOTS.translator(distro, read_wsl_conf)
}

/// The automount root of `distro` alone, the one its [`translator`] uses: for a Linux path
/// written for the distribution, such as the MCP line for Claude Code in WSL (RB-100-65). It
/// may wait for the share as [`translator`] does.
///
/// # Errors
///
/// [`PathError::InvalidDistro`] when `distro` cannot be a share name; nothing is read then.
pub fn mount_root(distro: &str) -> Result<String, PathError> {
    if !valid_distro(distro) {
        return Err(PathError::InvalidDistro(distro.to_owned()));
    }
    Ok(ROOTS.root(distro, read_wsl_conf))
}

/// The automount root `[automount] root` of the `wsl.conf` text `text`, normalized (`/win/` is
/// `/win`); `None` without the section or the key, or when the value is refused. Sections and
/// keys ignore case, a line starting with `#` or `;` is a comment, as is the rest of a line after
/// an unquoted value; a value may be in `"` or `'`. The last value taken counts.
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
        // A header may carry a comment after it (`[automount]  # drives`).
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
        if !key.trim().eq_ignore_ascii_case("root") {
            continue;
        }
        match value(raw).and_then(valid_root) {
            Some(valid) => root = Some(valid),
            None => tracing::warn!("the automount root of a wsl.conf is not a plain absolute path"),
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
/// `..`, backslash or control characters, normalized.
fn valid_root(value: &str) -> Option<String> {
    if value.is_empty() || value.len() > MAX_ROOT || value.chars().any(char::is_control) {
        return None;
    }
    normalize_linux(value).ok()
}

/// At most [`MAX_WSL_CONF`] bytes of the file at `path` as text (UTF-8, invalid sequences
/// replaced): [`ConfRead::Missing`] when there is none or it is longer,
/// [`ConfRead::Unavailable`] when it cannot be read.
pub fn read_capped(path: &Path) -> ConfRead {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return ConfRead::Missing,
        Err(error) => {
            tracing::debug!(%error, "wsl.conf cannot be opened");
            return ConfRead::Unavailable;
        }
    };
    let mut bytes = Vec::new();
    if let Err(error) = file.take(MAX_WSL_CONF + 1).read_to_end(&mut bytes) {
        tracing::debug!(%error, "wsl.conf cannot be read");
        return ConfRead::Unavailable;
    }
    if !u64::try_from(bytes.len()).is_ok_and(|len| len <= MAX_WSL_CONF) {
        tracing::warn!(
            limit = MAX_WSL_CONF,
            "wsl.conf is longer than rBrowser reads; the automount root stays /mnt"
        );
        return ConfRead::Missing;
    }
    ConfRead::Text(String::from_utf8_lossy(&bytes).into_owned())
}

/// The `wsl.conf` of `distro` through its share, `\\wsl.localhost\...` first, then
/// `\\wsl$\...`: the first text read with `read`. Windows reports a share it cannot reach (WSL
/// not up yet) as "not found" as well, so a missing file counts as [`ConfRead::Missing`] only
/// when the share's root answers to `reachable`; otherwise the file is [`ConfRead::Unavailable`]
/// and read again next time.
pub fn through_shares(
    distro: &str,
    read: impl Fn(&Path) -> ConfRead,
    reachable: impl Fn(&Path) -> bool,
) -> ConfRead {
    for host in [UncHost::Localhost, UncHost::Legacy] {
        let (Ok(file), Ok(root)) = (
            unc_path(distro, WSL_CONF, host),
            unc_path(distro, "/", host),
        ) else {
            return ConfRead::Missing;
        };
        match read(Path::new(&file)) {
            text @ ConfRead::Text(_) => return text,
            ConfRead::Missing if reachable(Path::new(&root)) => return ConfRead::Missing,
            ConfRead::Missing | ConfRead::Unavailable => {}
        }
    }
    ConfRead::Unavailable
}

/// The `wsl.conf` of `distro` through its share ([`through_shares`]).
#[cfg(windows)]
fn read_wsl_conf(distro: &str) -> ConfRead {
    through_shares(distro, read_capped, Path::is_dir)
}

/// Elsewhere there is no distribution share: WSL's default.
#[cfg(not(windows))]
fn read_wsl_conf(_distro: &str) -> ConfRead {
    ConfRead::Missing
}

#[cfg(test)]
#[path = "automount_tests.rs"]
mod tests;
