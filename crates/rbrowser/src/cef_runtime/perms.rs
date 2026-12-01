//! Who may change the person's CEF distribution (RB-100-11, Unix). The runtime runs inside
//! rBrowser, so its folder and every folder above it, up to the home folder or the root, must
//! belong to the person (or root) and must be writable by nobody else: a folder another user can
//! write is a folder another user can put a library into before the copy is made. On Windows the
//! ACLs decide; the handbook tells the person to build below their own profile.

use std::path::{Path, PathBuf};

use super::check::Problem;

/// A folder's owner and mode bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    /// The owner's user id.
    pub uid: u32,
    /// The mode bits (`st_mode`).
    pub mode: u32,
}

/// Group- and world-writable.
const OTHERS_WRITE: u32 = 0o022;

/// Whether a folder of `owner` lets anyone but the person `me` (and root) change it.
#[must_use]
pub fn loose(owner: Owner, me: u32) -> bool {
    (owner.uid != me && owner.uid != 0) || owner.mode & OTHERS_WRITE != 0
}

/// The folders checked for `root`: `root` and its parents up to `home` (included) or the root.
#[must_use]
pub fn chain(root: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    for folder in root.ancestors() {
        if folder.as_os_str().is_empty() {
            break;
        }
        folders.push(folder.to_path_buf());
        if home.is_some_and(|home| folder == home) {
            break;
        }
    }
    folders
}

/// The first folder of `folders` that is [`loose`] for `me`, by `owner_of`; a folder whose owner
/// cannot be read counts as loose.
#[must_use]
pub fn first_loose(
    folders: &[PathBuf],
    me: u32,
    owner_of: impl Fn(&Path) -> Option<Owner>,
) -> Option<PathBuf> {
    folders
        .iter()
        .find(|folder| owner_of(folder).is_none_or(|owner| loose(owner, me)))
        .cloned()
}

/// Unix: refuses `root` when it or a folder above it (up to `$HOME`) is [`loose`] for the owner
/// of `own`, a folder of rBrowser's (its local folder); elsewhere nothing is checked.
///
/// # Errors
///
/// [`Problem::Writable`] with the folder.
pub fn check_source(root: &Path, own: Option<&Path>) -> Result<(), Problem> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let owner_of = |path: &Path| {
            std::fs::metadata(path).ok().map(|meta| Owner {
                uid: meta.uid(),
                mode: meta.mode(),
            })
        };
        let me = own.and_then(owner_of).map(|owner| owner.uid);
        let root = super::copy::canonical(root);
        let home = std::env::var_os("HOME").map(|home| super::copy::canonical(Path::new(&home)));
        let folders = chain(&root, home.as_deref());
        let found = match me {
            Some(me) => first_loose(&folders, me, owner_of),
            None => Some(root.clone()),
        };
        if let Some(folder) = found {
            return Err(Problem::Writable {
                path: folder.to_string_lossy().into_owned(),
            });
        }
    }
    #[cfg(not(unix))]
    let _ = (root, own);
    Ok(())
}

#[cfg(test)]
#[path = "perms_tests.rs"]
mod tests;
