//! The check of a person's CEF distribution (RB-100-11): `include/cef_version.h` names exactly
//! the CEF version this rBrowser is built for (the full `CEF_VERSION`, commit hash and Chromium
//! version included), and every runtime file of the platform's [`super::layout::Layout`] is there. A flat
//! layout (Windows, Linux) looks for each file in `Release/`, `Resources/` and the folder, in
//! that order - `automate-git.py` keeps binaries and data apart, the `cef` crate's extraction in
//! the CEF cache holds them in the folder itself. macOS looks for the framework in `Release/` or
//! the folder, its files inside it, and a binary for this Mac's architecture ([`super::macho`]).

use std::io::Read as _;
use std::path::{Path, PathBuf};

use super::layout::Platform;
use super::macho;

/// The folders of a binary distribution the files are looked for in, before the folder itself.
const SUBDIRS: [&str; 2] = ["Release", "Resources"];
/// The most of `include/cef_version.h` read: the header is a few kilobytes.
const HEADER_LIMIT: u64 = 64 * 1024;
/// The longest version text taken from a header: it goes into a notice.
const VERSION_LIMIT: usize = 128;

/// A distribution that passed the check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Distribution {
    /// The folder the setting names.
    pub root: PathBuf,
    /// Its `CEF_VERSION`, the pinned one.
    pub version: String,
    /// The folders its files are taken from, in search order.
    pub dirs: Vec<PathBuf>,
    /// The library the person confirms (`Layout::library`).
    pub library: PathBuf,
    /// The framework folder (macOS).
    pub framework: Option<PathBuf>,
}

impl Distribution {
    /// Where `file` (a path relative to the runtime, `locales/en-US.pak`) lies.
    #[must_use]
    pub fn locate(&self, file: &str) -> Option<PathBuf> {
        locate(&self.dirs, file)
    }
}

/// Why a folder is no runtime this rBrowser can start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The setting names no folder.
    NotAFolder,
    /// `include/cef_version.h` is missing, unreadable or names no `CEF_VERSION`.
    NoVersion,
    /// The distribution is another CEF version.
    Version {
        /// The version its header names.
        found: String,
    },
    /// A file the runtime needs is missing.
    Missing {
        /// The file, relative to the runtime (`locales/en-US.pak`).
        file: String,
    },
    /// The folder or one above it can be changed by another user (Unix, [`super::perms`]).
    Writable {
        /// That folder.
        path: String,
    },
    /// The macOS framework is built for another architecture than this Mac's.
    Architecture {
        /// What its binary holds (`x86_64`), or `unknown` for no Mach-O.
        found: String,
        /// This Mac's (`arm64`).
        running: String,
    },
}

/// Checks the distribution at `root` against the version `expected` for `platform`.
///
/// # Errors
///
/// The first [`Problem`] found: no folder, no version, another version, a missing file, another
/// architecture.
pub fn check(root: &Path, expected: &str, platform: Platform) -> Result<Distribution, Problem> {
    if !root.is_dir() {
        return Err(Problem::NotAFolder);
    }
    let header = read_head(&root.join("include").join("cef_version.h"), HEADER_LIMIT)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or(Problem::NoVersion)?;
    let version = parse_version(&header).ok_or(Problem::NoVersion)?;
    if version != expected {
        return Err(Problem::Version { found: version });
    }
    let dirs = search_dirs(root);
    let layout = platform.layout();
    let Some(framework) = layout.framework else {
        require(&dirs, layout.required)?;
        let library = locate(&dirs, layout.library).ok_or_else(|| missing(layout.library))?;
        return Ok(Distribution {
            root: root.to_path_buf(),
            version,
            dirs,
            library,
            framework: None,
        });
    };
    let framework = dirs
        .iter()
        .map(|dir| dir.join(framework))
        .find(|dir| dir.is_dir())
        .ok_or_else(|| missing(framework))?;
    require(std::slice::from_ref(&framework), layout.required)?;
    let library = framework.join(layout.library);
    if let Platform::MacOs(arch) = platform {
        let found =
            read_head(&library, macho::HEADER_BYTES).and_then(|bytes| macho::architectures(&bytes));
        if !found.as_ref().is_some_and(|archs| archs.contains(&arch)) {
            let found = found.map_or_else(
                || "unknown".to_owned(),
                |archs| {
                    archs
                        .iter()
                        .map(|arch| arch.name())
                        .collect::<Vec<_>>()
                        .join(", ")
                },
            );
            return Err(Problem::Architecture {
                found,
                running: arch.name(),
            });
        }
    }
    Ok(Distribution {
        root: root.to_path_buf(),
        version,
        dirs,
        library,
        framework: Some(framework),
    })
}

/// The `CEF_VERSION` a `cef_version.h` defines (`#define CEF_VERSION "158.0.6+g...+chromium-..."`);
/// `None` without one, or for one too long to be a version.
#[must_use]
pub fn parse_version(header: &str) -> Option<String> {
    header.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if words.next() != Some("#define") || words.next() != Some("CEF_VERSION") {
            return None;
        }
        let value = words.next()?;
        let version = value.strip_prefix('"')?.strip_suffix('"')?;
        let plain = version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '_'));
        (plain && !version.is_empty() && version.len() <= VERSION_LIMIT).then(|| version.to_owned())
    })
}

/// `Release/` and `Resources/` where they exist, then `root` itself.
#[must_use]
pub fn search_dirs(root: &Path) -> Vec<PathBuf> {
    SUBDIRS
        .iter()
        .map(|dir| root.join(dir))
        .filter(|dir| dir.is_dir())
        .chain(std::iter::once(root.to_path_buf()))
        .collect()
}

/// The first of `dirs` that holds the file `file`.
#[must_use]
pub fn locate(dirs: &[PathBuf], file: &str) -> Option<PathBuf> {
    dirs.iter()
        .map(|dir| dir.join(file))
        .find(|path| path.is_file())
}

/// Every one of `files` in one of `dirs`, else the first missing.
fn require(dirs: &[PathBuf], files: &[&str]) -> Result<(), Problem> {
    match files.iter().find(|file| locate(dirs, file).is_none()) {
        Some(file) => Err(missing(file)),
        None => Ok(()),
    }
}

fn missing(file: &str) -> Problem {
    Problem::Missing {
        file: file.to_owned(),
    }
}

/// The first `limit` bytes of the file at `path` (fewer for a shorter file).
fn read_head(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(limit).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
