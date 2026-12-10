//! The project folder on the command line, as `rbrowser` and the bridge read it (moved here from
//! `rbrowser`'s `cli::paths` for RB-099-40, which re-exports it): made absolute, and - when the
//! program is started from WSL through interop - a Linux path translated to the Windows side
//! (`/home/u/app` -> `\\wsl.localhost\<distro>\home\u\app`, `/mnt/c/x` -> `C:\x`, under the
//! distribution's automount root, [`crate::automount`], RB-100-65). The full translation
//! (network mode, other mounts) is `rb-wsl`'s (RB-030-04); this is the simple one a command line
//! needs.

use std::path::{Component, Path, PathBuf};

/// The share every WSL distribution is reached under from Windows.
const WSL_SHARE: &str = "\\\\wsl.localhost\\";

/// Why a path cannot be used.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    /// A Linux path, but the WSL distribution it belongs to is not known.
    #[error(
        "a Linux path needs its WSL distribution - start rbrowser from that distribution or pass a Windows path"
    )]
    NoDistro,
}

/// `text` as the Windows side reads it. With `windows` set, an absolute Linux path is
/// translated: `<root>/<drive>/...` to the drive - `<root>` the automount root of `distro`'s
/// `wsl.conf` ([`crate::automount::mount_root`]), `/mnt` without a distribution - anything else
/// to the WSL share of `distro`. Every other path, and every path on another platform, stays as
/// written.
pub fn translate(text: &str, windows: bool, distro: Option<&str>) -> Result<String, PathError> {
    translate_with(text, windows, distro, crate::automount::mount_root)
}

/// [`translate`] with the automount root of a distribution from `mount_root` (given the
/// distribution's name): asked only with a valid distribution and only for a path that names a
/// drive letter, so a plain Linux folder reads no `wsl.conf`.
pub fn translate_with(
    text: &str,
    windows: bool,
    distro: Option<&str>,
    mount_root: impl FnOnce(&str) -> String,
) -> Result<String, PathError> {
    if !windows || !text.starts_with('/') || text.starts_with("//") {
        return Ok(text.to_owned());
    }
    let parts: Vec<&str> = text.split('/').filter(|part| !part.is_empty()).collect();
    let distro = distro.filter(|name| valid_distro(name));
    if parts.iter().any(|part| is_drive(part)) {
        let root = distro.map_or_else(
            || crate::automount::DEFAULT_MOUNT_ROOT.to_owned(),
            mount_root,
        );
        let root: Vec<&str> = root.split('/').filter(|part| !part.is_empty()).collect();
        if let Some([drive, rest @ ..]) = parts.strip_prefix(root.as_slice())
            && is_drive(drive)
        {
            return Ok(format!(
                "{}:\\{}",
                drive.to_ascii_uppercase(),
                rest.join("\\")
            ));
        }
    }
    let distro = distro.ok_or(PathError::NoDistro)?;
    Ok(format!("{WSL_SHARE}{distro}\\{}", parts.join("\\")))
}

/// Whether `name` can be a drive's mount folder: one ASCII letter.
fn is_drive(name: &str) -> bool {
    name.len() == 1 && name.chars().all(|c| c.is_ascii_alphabetic())
}

/// The WSL distribution of a working folder on the share (`\\wsl.localhost\<distro>\...`,
/// `\\wsl$\<distro>\...`, also in the `\\?\UNC\` form): what Windows sets as the working folder
/// when a Windows program is started from a Linux folder.
pub fn distro_from_cwd(cwd: &str) -> Option<String> {
    let text = cwd.replace('/', "\\");
    let lower = text.to_ascii_lowercase();
    let start = [
        "\\\\?\\unc\\wsl.localhost\\",
        "\\\\?\\unc\\wsl$\\",
        "\\\\wsl.localhost\\",
        "\\\\wsl$\\",
    ]
    .iter()
    .find(|prefix| lower.starts_with(**prefix))
    .map(|prefix| prefix.len())?;
    let name = text.get(start..)?.split('\\').next()?;
    valid_distro(name).then(|| name.to_owned())
}

/// Whether `name` can be a WSL distribution: letters, digits, `. _ -`, not only dots - the one
/// rule (RB-100-37) `rb-wsl` holds as well.
pub use rb_util::win_name::valid_distro;

/// `path` made absolute against `cwd`, with `.` and `..` resolved by the text alone (no link is
/// followed, nothing needs to exist).
pub fn absolute(path: &Path, cwd: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
