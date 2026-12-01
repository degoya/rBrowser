//! The macOS copy of a person's own CEF runtime (RB-100-11): a whole `rBrowser.app` in the copy's
//! folder, built from the installed bundle with its
//! `Contents/Frameworks/Chromium Embedded Framework.framework` made of the person's framework -
//! exactly the files of the layout (`super::layout::MACOS`). The copy keeps the program's
//! executable, its `Info.plist`, the five helper apps (CEF starts its subprocesses from them, and
//! they load the framework relative to their own bundle - the copy) and the files at the top of
//! `Contents/Resources` (the icon); the shell, the plugins, Node and the sidecar stay in the
//! installed bundle, which the marker names (`rb_util::program`). The installed bundle's seals
//! (`_CodeSignature`) are not copied. Before the staged copy takes its place, the macOS part
//! removes the quarantine attribute `fs::copy` carries over from a downloaded source - from the
//! copy only, never from the source ([`unquarantine_command`]) - and signs it ad hoc
//! ([`codesign_command`]): the person's framework breaks the bundle's seal, and arm64 code must
//! be signed. Pure file work, tested everywhere.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use rb_process::NoConsoleWindow as _;

use super::check::Distribution;
use super::copy::{Item, Plan, files_in, runtime_items};
use super::layout::{FRAMEWORK, MACOS};

/// The system's code signing tool; never one from the `PATH`.
pub const CODESIGN: &str = "/usr/bin/codesign";
/// The system's extended attribute tool; never one from the `PATH`.
pub const XATTR: &str = "/usr/bin/xattr";
/// The attribute Gatekeeper marks a downloaded file with.
pub const QUARANTINE: &str = "com.apple.quarantine";
/// The bundle's folders the copy leaves out at any depth: the installed seals.
const SEAL: &str = "_CodeSignature";

/// The `.app` bundle the executable `exe` (`<name>.app/Contents/MacOS/<exe>`) lies in.
#[must_use]
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let shaped = macos.file_name() == Some("MacOS".as_ref())
        && contents.file_name() == Some("Contents".as_ref())
        && app.extension().is_some_and(|extension| extension == "app");
    shaped.then(|| app.to_path_buf())
}

/// The plan of the copy of the installed bundle of `program` (its executable) with
/// `distribution`'s framework: the runtime (the layout's framework files) into
/// `<name>.app/Contents/Frameworks/<framework>`, and the program's files - the top of `Contents`,
/// the executable, the helper apps whole, the top of `Contents/Resources` - into `<name>.app`.
///
/// # Errors
///
/// `program` lies in no bundle, a folder cannot be read, or a file of the framework is missing.
pub fn plan(distribution: &Distribution, program: &Path) -> io::Result<Plan> {
    let app =
        bundle_of(program).ok_or_else(|| io::Error::other("the program lies in no .app bundle"))?;
    let name = PathBuf::from(
        app.file_name()
            .ok_or_else(|| io::Error::other("the bundle has no name"))?,
    );
    let contents = app.join("Contents");
    let mut sources = files_in(&contents)?;
    // The program's own executable only: the MCP bridge runs from its own copy (RB-099-40).
    sources.push(program.to_path_buf());
    sources.extend(files_in(&contents.join("Resources"))?);
    for entry in fs::read_dir(contents.join("Frameworks"))? {
        let helper = entry?.path();
        let is_app = helper
            .extension()
            .is_some_and(|extension| extension == "app");
        if is_app && helper.is_dir() {
            sources.extend(files_below(&helper)?);
        }
    }
    let mut program_items = Vec::new();
    for from in sources {
        let inside = from
            .strip_prefix(&app)
            .map_err(io::Error::other)?
            .to_path_buf();
        if !inside
            .components()
            .any(|part| part == Component::Normal(SEAL.as_ref()))
        {
            program_items.push(Item {
                to: name.join(inside),
                from,
            });
        }
    }
    let exe = name.join(program.strip_prefix(&app).map_err(io::Error::other)?);
    Ok(Plan {
        runtime: runtime_items(distribution, &MACOS)?,
        runtime_into: name.join("Contents").join("Frameworks").join(FRAMEWORK),
        program: program_items,
        exe,
    })
}

/// `/usr/bin/codesign --force --deep --sign - <bundle>`: signs the copy ad hoc, its framework,
/// libraries and helpers included.
#[must_use]
pub fn codesign_command(bundle: &Path) -> Command {
    let mut command = Command::new(CODESIGN);
    command
        .args(["--force", "--deep", "--sign", "-"])
        .arg(bundle)
        .no_console_window();
    command
}

/// `/usr/bin/xattr -d -r com.apple.quarantine <bundle>`: the quarantine attribute off every file
/// of the staged copy (and nothing else).
#[must_use]
pub fn unquarantine_command(bundle: &Path) -> Command {
    let mut command = Command::new(XATTR);
    command
        .args(["-d", "-r", QUARANTINE])
        .arg(bundle)
        .no_console_window();
    command
}

/// Every file below `dir`, at any depth; a link is not followed (a link out of the bundle would
/// break its seal).
fn files_below(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
#[path = "copy_bundle_tests.rs"]
mod tests;
