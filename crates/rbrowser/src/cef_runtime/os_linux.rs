//! The Linux x64 part of an own CEF runtime (RB-100-11), behind the seam every platform's part
//! gives (`platform`, `sync`, `relaunch`, `hold`): a flat copy of the runtime beside the program's
//! `rbrowser` ([`LINUX`]), which finds the copy's `libcef.so` through its RUNPATH `$ORIGIN`
//! (`build.rs`), run in place of this process (`exec`) before CEF loads.
//!
//! Before anything is copied, two checks:
//!
//! - **The library**: the ELF header of the person's `libcef.so` must say x86-64 ([`machine`]).
//! - **The sandbox**: the copy lives in the user's local folder, where it cannot carry a
//!   root-owned setuid `chrome-sandbox`, so Chromium can sandbox it only with unprivileged user
//!   namespaces. The copy starts only where the kernel allows them ([`namespaces`], from the
//!   switches `crate::sandbox_linux` reads); else the bundled runtime runs and the reason names
//!   the switch. Never `--no-sandbox`, never a setuid copy: the layout leaves `chrome-sandbox`
//!   out, and every file of the staged copy gets its mode here - programs and libraries `0755`,
//!   the rest `0644`.
//!
//! The copy is made whole in a staging folder and renamed into place (`super::sync`), so a copy
//! running for another project keeps its program and libraries.

use std::fs::{self, File, Permissions};
use std::io::{self, Read as _};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Command;

use super::check::Distribution;
use super::copy::{self, Synced};
use super::layout::{LINUX, Platform};
use super::sync::{self, Request, SyncError};
use crate::sandbox_linux::{self, Probe};

/// The ELF magic, `e_ident[0..4]`.
const ELF_MAGIC: &[u8; 4] = b"\x7fELF";
/// `EM_X86_64`.
const EM_X86_64: u16 = 62;
/// `EM_AARCH64`.
const EM_AARCH64: u16 = 183;
/// The bytes [`machine`] reads: `e_ident` (16), `e_type` (2), `e_machine` (2).
const ELF_HEADER_BYTES: u64 = 20;
/// The mode of the copy's programs and shared libraries.
const EXECUTABLE: u32 = 0o755;
/// The mode of every other file of the copy.
const PLAIN: u32 = 0o644;

/// The platform this build starts an own runtime on: Linux x64.
pub fn platform() -> Option<Platform> {
    cfg!(target_arch = "x86_64").then_some(Platform::Linux)
}

/// `exec` replaces this process: the start flushes its log first.
pub const REPLACES_PROCESS: bool = true;

/// Brings the copy of `distribution` (its runtime confirmed with `manifest`) for the installation
/// of `program` up to date under `base`, once its library is x86-64 and the kernel lets Chromium
/// sandbox it with user namespaces.
///
/// # Errors
///
/// The library is no x86-64 ELF or the kernel refuses unprivileged user namespaces
/// ([`io::ErrorKind::Unsupported`], the switch named), or [`SyncError`].
pub fn sync(
    distribution: &Distribution,
    manifest: &str,
    program: &Path,
    base: &Path,
) -> Result<Synced, SyncError> {
    check_library(&distribution.library)?;
    let install_dir = program.parent().unwrap_or_else(|| Path::new("/"));
    namespaces(&sandbox_linux::probe(install_dir)).map_err(Blocked::error)?;
    copy_runtime(distribution, manifest, program, base)
}

/// Runs `command` (the copy's `rbrowser` with this start's arguments) in place of this process;
/// returns only when that failed. Rust opens every file close-on-exec, so the copy inherits the
/// standard handles and nothing else this process opened.
///
/// # Errors
///
/// The copy could not be run.
pub fn relaunch(command: &mut Command) -> io::Result<()> {
    Err(command.exec())
}

/// Nothing to hold on Linux: an installer replaces files by renaming, which a running copy does
/// not notice.
pub fn hold(_program: &Path) {}

/// The machine an ELF file is built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Machine {
    /// 64-bit, little-endian, `EM_X86_64`: what this rBrowser runs on.
    X86_64,
    /// 64-bit, little-endian, `EM_AARCH64`.
    Aarch64,
    /// Anything else: its word size and `e_machine`.
    Other {
        /// 32 or 64.
        bits: u8,
        /// `e_machine`.
        code: u16,
    },
}

impl Machine {
    /// The name a person reads.
    fn name(self) -> String {
        match self {
            Self::X86_64 => "x86-64".to_owned(),
            Self::Aarch64 => "aarch64".to_owned(),
            Self::Other { bits, code } => format!("ELF machine {code} ({bits}-bit)"),
        }
    }
}

/// The machine of the ELF file whose first bytes are `header`; `None` for what is no ELF file or
/// a header cut short.
fn machine(header: &[u8]) -> Option<Machine> {
    if header.get(..4)? != ELF_MAGIC {
        return None;
    }
    let bits = match header.get(4)? {
        1 => 32,
        2 => 64,
        _ => return None,
    };
    let bytes: [u8; 2] = header.get(18..20)?.try_into().ok()?;
    let (code, little) = match header.get(5)? {
        1 => (u16::from_le_bytes(bytes), true),
        2 => (u16::from_be_bytes(bytes), false),
        _ => return None,
    };
    Some(match (bits, little, code) {
        (64, true, EM_X86_64) => Machine::X86_64,
        (64, true, EM_AARCH64) => Machine::Aarch64,
        _ => Machine::Other { bits, code },
    })
}

/// Whether the library at `path` is an x86-64 ELF file.
///
/// # Errors
///
/// It cannot be read, is no ELF file, or is built for another machine
/// ([`io::ErrorKind::Unsupported`]).
fn check_library(path: &Path) -> io::Result<()> {
    let mut header = Vec::new();
    File::open(path)?
        .take(ELF_HEADER_BYTES)
        .read_to_end(&mut header)?;
    let refused = |found: &str| {
        io::Error::new(
            io::ErrorKind::Unsupported,
            format!(
                "{} is {found}; this rBrowser runs on x86-64",
                path.display()
            ),
        )
    };
    match machine(&header) {
        Some(Machine::X86_64) => Ok(()),
        Some(other) => Err(refused(&format!("built for {}", other.name()))),
        None => Err(refused("no ELF library")),
    }
}

/// Why the kernel gives the copy no user namespaces for Chromium's sandbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Blocked {
    /// `user.max_user_namespaces` is 0, unreadable, or not there (a kernel without them).
    NoNamespaces,
    /// Debian's `kernel.unprivileged_userns_clone` is not 1.
    DebianSwitch,
    /// AppArmor restricts them (Ubuntu 23.10 and later):
    /// `kernel.apparmor_restrict_unprivileged_userns` is not 0; a profile for one program's path
    /// cannot cover the copy's.
    AppArmor,
}

impl Blocked {
    /// The reason in English, as the notice's `error` names it.
    fn text(self) -> &'static str {
        match self {
            Self::NoNamespaces => {
                "the Chromium sandbox needs unprivileged user namespaces, and the kernel has none \
                 (user.max_user_namespaces)"
            }
            Self::DebianSwitch => {
                "the Chromium sandbox needs unprivileged user namespaces, and \
                 kernel.unprivileged_userns_clone turns them off"
            }
            Self::AppArmor => {
                "the Chromium sandbox needs unprivileged user namespaces, and AppArmor restricts \
                 them (kernel.apparmor_restrict_unprivileged_userns)"
            }
        }
    }

    /// The error [`sync`] returns.
    fn error(self) -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, self.text())
    }
}

/// Whether Chromium can sandbox the copy with unprivileged user namespaces, by the kernel's
/// switches in `probe`. Stricter than `crate::sandbox_linux::verdict`, where Chromium's own check
/// decides what is unclear: the copy starts only on a clear yes, and the setuid helper of the
/// installation never counts.
fn namespaces(probe: &Probe) -> Result<(), Blocked> {
    let max = trimmed(probe.max_user_namespaces.as_deref()).and_then(|max| max.parse::<u64>().ok());
    if max.is_none_or(|max| max == 0) {
        return Err(Blocked::NoNamespaces);
    }
    if trimmed(probe.unprivileged_userns_clone.as_deref()).is_some_and(|switch| switch != "1") {
        return Err(Blocked::DebianSwitch);
    }
    if trimmed(probe.apparmor_restrict_unprivileged_userns.as_deref())
        .is_some_and(|switch| switch != "0")
    {
        return Err(Blocked::AppArmor);
    }
    Ok(())
}

/// A switch's value as read from `/proc/sys`, without its line end.
fn trimmed(value: Option<&str>) -> Option<&str> {
    value.map(str::trim)
}

/// The mode of the copy's file `relative`: programs (the copy's `rbrowser`) and shared libraries
/// (`*.so`, `*.so.1`) executable, everything else plain - never setuid or setgid.
fn mode_for(relative: &Path) -> u32 {
    let name = relative
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    if relative == Path::new(LINUX.copy_exe) || shared_library(&name) {
        EXECUTABLE
    } else {
        PLAIN
    }
}

/// Whether `name` is a shared library's: `<stem>.so`, or `<stem>.so.<digits>[.<digits>...]`.
fn shared_library(name: &str) -> bool {
    name.split_once(".so").is_some_and(|(stem, rest)| {
        !stem.is_empty()
            && (rest.is_empty()
                || rest.strip_prefix('.').is_some_and(|version| {
                    version
                        .split('.')
                        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
                }))
    })
}

/// The flat copy itself, after the checks: the plan of [`copy::plan_flat`] for [`LINUX`], made
/// by [`sync::sync`], every staged file given its [`mode_for`].
fn copy_runtime(
    distribution: &Distribution,
    manifest: &str,
    program: &Path,
    base: &Path,
) -> Result<Synced, SyncError> {
    let install_dir = program
        .parent()
        .ok_or_else(|| io::Error::other("the program has no folder"))?;
    let plan = copy::plan_flat(distribution, install_dir, &LINUX)?;
    let target = copy::target_dir(base, distribution, manifest, install_dir);
    let source = distribution.root.to_string_lossy();
    let request = Request {
        plan: &plan,
        target: &target,
        confirmed: manifest,
        program,
        source: &source,
        hash: &super::confirm::sha256_of,
    };
    sync::sync(&request, &|staged| set_modes(staged, Path::new("")))
}

/// Gives every file below `dir` (at `relative` in the copy) its [`mode_for`].
fn set_modes(dir: &Path, relative: &Path) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let inside = relative.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            set_modes(&path, &inside)?;
        } else {
            fs::set_permissions(&path, Permissions::from_mode(mode_for(&inside)))?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "os_linux_tests.rs"]
mod tests;
