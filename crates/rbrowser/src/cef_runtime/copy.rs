//! What a copy of a person's own CEF runtime holds and where it lies (RB-100-11). The program's
//! executable, its own library and the CEF runtime must lie together (Windows' sandboxed layout,
//! ADR 0001: `rbrowser.exe`, `rbrowser.dll` and `libcef.dll`; on Linux `rbrowser` beside
//! `libcef.so`; on macOS a whole bundle, [`super::copy_bundle`]), so the runtime of the person's
//! distribution and the program's files go into a folder of their own under the local folder,
//! `<local>/cef-runtime/<cef version>-<sha8 of the runtime's manifest>-<sha8 of the
//! installation>/` - one per build and installation. [`super::sync`] makes and replaces it.
//!
//! The marker [`MARKER`] in the copy's folder names the installation: the copy finds `ui/`, the
//! plugins, Node, the sidecar and the MCP bridge there (`rb_util::program`), and knows it is the
//! copy, so it never starts another one. A marker counts only in a folder directly in a
//! `cef-runtime` folder of the local folder, both sides compared as canonical paths
//! ([`is_copy_dir`]), so a symlinked home never hides the copy from itself.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use super::check::Distribution;
use super::layout::{Layout, Locales, locale_pack};

/// The marker in the copy's folder: the installation and the distribution it came from.
pub const MARKER: &str = "rbrowser-install.json";
/// Hex digits of a hash in the folder name.
const SHORT: usize = 8;

/// One file of a copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The file it is copied from.
    pub from: PathBuf,
    /// Where it goes: for the runtime relative to the runtime's place in the copy (and the name
    /// the manifest gives it), for the program relative to the copy's folder.
    pub to: PathBuf,
}

/// The files of a copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The person's runtime: exactly the files of the layout ([`runtime_items`]).
    pub runtime: Vec<Item>,
    /// Where the runtime goes in the copy's folder (`""` flat, the framework in the bundle on
    /// macOS).
    pub runtime_into: PathBuf,
    /// The program's own files from the installation.
    pub program: Vec<Item>,
    /// The copy's executable, relative to its folder.
    pub exe: PathBuf,
}

/// The marker's content.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    /// The installation's executable.
    pub program: PathBuf,
    /// The distribution folder, as the setting named it.
    pub source: String,
}

/// What a sync gives the start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Synced {
    /// The copy's executable, which the start runs.
    pub exe: PathBuf,
    /// How many files were copied (0: the copy was up to date).
    pub copied: usize,
}

/// The installation's part of a copy's folder name: 8 hex digits of its folder, case-folded on
/// Windows (`windows`), where `C:\Tools` and `c:\tools` are one folder.
#[must_use]
pub fn install_key(install_dir: &Path, windows: bool) -> String {
    let mut folder = install_dir.to_string_lossy().into_owned();
    if windows {
        folder = folder.replace('\\', "/").to_lowercase();
    }
    let hash = rb_util::hex(Sha256::digest(folder.trim_end_matches('/').as_bytes()).as_slice());
    hash.get(..SHORT).unwrap_or(&hash).to_owned()
}

/// The name of the copy's folder for the CEF `version`, a runtime whose manifest has `digest`
/// and the installation key `install`: `158.0.6-<digest8>-<install8>`.
#[must_use]
pub fn folder_name(version: &str, digest: &str, install: &str) -> String {
    let short = version.split('+').next().unwrap_or(version);
    let runtime: String = digest.chars().take(SHORT).collect();
    format!("{short}-{runtime}-{install}")
}

/// The copy's folder under `base` (`<local>/cef-runtime`) for `distribution`, a runtime of
/// `digest` and the installation in `install_dir`.
#[must_use]
pub fn target_dir(
    base: &Path,
    distribution: &Distribution,
    digest: &str,
    install_dir: &Path,
) -> PathBuf {
    let install = install_key(install_dir, cfg!(windows));
    base.join(folder_name(&distribution.version, digest, &install))
}

/// The runtime files the copy takes from `distribution` for `layout`, relative to the runtime's
/// root (the folders searched, or the framework): every required file, the optional ones that
/// exist and the language packs named like a locale - nothing else.
///
/// # Errors
///
/// A required file is missing, or a folder cannot be read.
pub fn runtime_items(distribution: &Distribution, layout: &Layout) -> io::Result<Vec<Item>> {
    let roots: Vec<PathBuf> = match &distribution.framework {
        Some(framework) => vec![framework.clone()],
        None => distribution.dirs.clone(),
    };
    let find = |file: &str| super::check::locate(&roots, file);
    let mut items = Vec::new();
    for file in layout.required {
        let from = find(file)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{file} is missing")))?;
        items.push(Item {
            from,
            to: PathBuf::from(file),
        });
    }
    for file in layout.optional {
        if let Some(from) = find(file) {
            items.push(Item {
                from,
                to: PathBuf::from(file),
            });
        }
    }
    let (Locales::Packs(folder) | Locales::Lproj(folder)) = layout.locales;
    if let Some(dir) = roots
        .iter()
        .map(|root| root.join(folder))
        .find(|dir| dir.is_dir())
    {
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            let Some(name) = name.filter(|name| locale_pack(name, layout.locales)) else {
                continue;
            };
            let (from, to) = match layout.locales {
                Locales::Packs(_) => (path.clone(), Path::new(folder).join(&name)),
                Locales::Lproj(_) => (
                    path.join("locale.pak"),
                    Path::new(folder).join(&name).join("locale.pak"),
                ),
            };
            if from.is_file() && !items.iter().any(|item| item.to == to) {
                items.push(Item { from, to });
            }
        }
    }
    items.sort_by(|a, b| a.to.cmp(&b.to));
    Ok(items)
}

/// The plan of a flat copy for `layout` (Windows, Linux): the runtime's files and the program's
/// files of `install_dir`.
///
/// # Errors
///
/// A runtime file or a required program file is missing, or a folder cannot be read.
pub fn plan_flat(
    distribution: &Distribution,
    install_dir: &Path,
    layout: &Layout,
) -> io::Result<Plan> {
    let runtime = runtime_items(distribution, layout)?;
    let mut program = Vec::new();
    for (index, name) in layout.program_files.iter().enumerate() {
        let from = install_dir.join(name);
        if from.is_file() {
            program.push(Item {
                from,
                to: PathBuf::from(name),
            });
        } else if index < layout.program_required {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} has no {name}", install_dir.display()),
            ));
        }
    }
    Ok(Plan {
        runtime,
        runtime_into: PathBuf::new(),
        program,
        exe: PathBuf::from(layout.copy_exe),
    })
}

/// Writes the marker of the copy in `target` for the installation of `program` and the
/// distribution folder `source`.
///
/// # Errors
///
/// The marker cannot be written.
pub fn write_marker(target: &Path, program: &Path, source: &str) -> io::Result<()> {
    let marker = Marker {
        program: program.to_path_buf(),
        source: source.to_owned(),
    };
    let text = serde_json::to_vec_pretty(&marker).map_err(io::Error::other)?;
    rb_util::fs::write_atomic(&target.join(MARKER), &text)
}

/// The marker in `dir`; `None` when there is none, it does not read, or its program is no
/// absolute path.
#[must_use]
pub fn read_marker(dir: &Path) -> Option<Marker> {
    let text = fs::read_to_string(dir.join(MARKER)).ok()?;
    let marker: Marker = serde_json::from_str(&text).ok()?;
    marker.program.is_absolute().then_some(marker)
}

/// `path` as the file system names it (links resolved); `path` itself when it does not exist.
#[must_use]
pub fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Whether `dir`, the folder of a marker, is a copy's folder: one directly in one of `bases`
/// (`<local>/cef-runtime`, installed or portable). Both sides are made canonical first.
#[must_use]
pub fn is_copy_dir(dir: &Path, bases: &[PathBuf]) -> bool {
    canonical(dir)
        .parent()
        .is_some_and(|parent| bases.iter().any(|base| same_path(parent, &canonical(base))))
}

/// Whether `path` lies below one of `bases` at any depth, both made canonical: a program there
/// runs from a copy (or a copy's leftover) and never makes or starts another.
#[must_use]
pub fn is_below_base(path: &Path, bases: &[PathBuf]) -> bool {
    let path = canonical(path);
    bases.iter().any(|base| {
        let base = canonical(base);
        path.ancestors()
            .skip(1)
            .any(|ancestor| same_path(ancestor, &base))
    })
}

/// Whether `a` and `b` are one path; without regard to case on Windows.
fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    } else {
        a == b
    }
}

/// The folder of the copy an executable `exe` runs from, where its marker lies: the folder of a
/// macOS bundle's executable (`<folder>/<name>.app/Contents/MacOS/<exe>`) when `exe` lies in one,
/// else the executable's own folder.
#[must_use]
pub fn marker_dir_of(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    let bundle = dir
        .parent()
        .filter(|_| dir.file_name() == Some("MacOS".as_ref()))
        .filter(|contents| contents.file_name() == Some("Contents".as_ref()))
        .and_then(Path::parent)
        .filter(|app| app.extension().is_some_and(|extension| extension == "app"));
    match bundle {
        Some(app) => app.parent().map(Path::to_path_buf),
        None => Some(dir.to_path_buf()),
    }
}

/// The files (not folders) directly in `dir`, sorted.
///
/// # Errors
///
/// The folder cannot be read.
pub fn files_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
#[path = "copy_tests.rs"]
mod tests;
