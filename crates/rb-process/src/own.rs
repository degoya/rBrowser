//! The processes whose program lies in a folder - rBrowser's program folder (RB-099-32). On
//! Windows a running program and the DLLs it loaded cannot be overwritten or deleted, so after
//! the window closed anything still running from the folder keeps it from being replaced: an MCP
//! bridge (`rbrowser mcp`, which an MCP client runs for its whole session), a CEF child or the
//! crash handler after an end that did not wait for them, the sidecar. [`processes_in`] lists
//! them with their [`ProcessRole`]; the diagnostics and the updater name them ([`describe`]),
//! and the browser process lets go of its own CEF children at its end ([`end_leftovers`]).
//!
//! A job object around the browser process is not used for that: Chromium's sandbox puts every
//! sandboxed child into a job of its own with UI restrictions, and Windows nests no job that
//! carries UI restrictions - the children could no longer start, or only with Chromium's
//! `--allow-no-sandbox-job`, which drops their job limits. A job would also take along what
//! rBrowser starts for the person (the default browser through the shell, another project's
//! window).
//!
//! Windows reads the processes with a Toolhelp snapshot, their images and command lines through
//! the process handle (`own_windows.rs`); Linux reads `/proc`; elsewhere the listing is
//! `Unsupported`. Only Windows ends a process.

use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use crate::role::{ProcessRole, role_of};

#[cfg(windows)]
#[path = "own_windows.rs"]
mod platform;

#[cfg(target_os = "linux")]
#[path = "own_linux.rs"]
mod platform;

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    //! No listing: nothing is ever read or ended.

    use std::io;
    use std::path::Path;

    #[allow(
        dead_code,
        reason = "nothing is read here: the listing refuses before a process is made"
    )]
    pub struct Raw {
        pub pid: u32,
        pub parent: u32,
        pub image: std::path::PathBuf,
        pub command_line: String,
    }

    /// Whether a process is ended here.
    pub const CAN_END: bool = false;

    pub fn list(_inside: &dyn Fn(&Path) -> bool) -> io::Result<Vec<Raw>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "processes are listed on Windows and Linux only",
        ))
    }

    pub fn end(_pid: u32, _image: &Path) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "processes are ended on Windows only",
        ))
    }
}

/// How often [`end_leftovers`] looks again while it waits.
const POLL: Duration = Duration::from_millis(100);

/// A process whose program lies in the folder asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnProcess {
    /// Its id.
    pub pid: u32,
    /// The id of the process that started it (it may have ended since).
    pub parent: u32,
    /// Its program, a full path.
    pub image: PathBuf,
    /// What it is, from its program and its command line.
    pub role: ProcessRole,
}

/// Every running process whose program lies in `folder`, at any depth. A process whose program
/// or command line cannot be read (another user's, a protected one) is left out.
///
/// # Errors
///
/// The processes cannot be listed (`Unsupported` outside Windows and Linux).
pub fn processes_in(folder: &Path) -> io::Result<Vec<OwnProcess>> {
    let ignore_case = cfg!(windows);
    // The command line is read only for a program inside the folder.
    Ok(
        platform::list(&|image| is_inside(image, folder, ignore_case))?
            .into_iter()
            .map(|raw| OwnProcess {
                role: role_of(&raw.image.to_string_lossy(), &raw.command_line),
                pid: raw.pid,
                parent: raw.parent,
                image: raw.image,
            })
            .collect(),
    )
}

/// Whether `image` lies in `folder` or below it, by whole components; Windows' paths compare
/// without case (`ignore_case`).
#[must_use]
pub fn is_inside(image: &Path, folder: &Path, ignore_case: bool) -> bool {
    let fold = |path: &Path| -> Vec<String> {
        path.components()
            .filter(|component| !matches!(component, Component::CurDir))
            .map(|component| {
                let text = component.as_os_str().to_string_lossy().into_owned();
                if ignore_case {
                    text.to_lowercase()
                } else {
                    text
                }
            })
            .collect()
    };
    // A Windows path read on another system is one component: its separators count too.
    let split = |parts: Vec<String>| -> Vec<String> {
        parts
            .iter()
            .flat_map(|part| part.split('\\').map(str::to_owned).collect::<Vec<_>>())
            .filter(|part| !part.is_empty())
            .collect()
    };
    let image = split(fold(image));
    let folder = split(fold(folder));
    !folder.is_empty() && image.len() > folder.len() && image.starts_with(&folder)
}

/// The CEF children of the browser process `own` in `list`: what CEF started for it and has no
/// reason to outlive it. Never the sidecar (its job ends it), another window, a bridge, or the
/// crash handler, which ends once its clients have ([`own_crash_handler`]).
#[must_use]
pub fn leftover_children(list: &[OwnProcess], own: u32) -> Vec<&OwnProcess> {
    list.iter()
        .filter(|process| {
            process.parent == own && process.role.is_cef_child() && !own_crash_handler(process, own)
        })
        .collect()
}

/// Whether `process` is the crash handler of the browser process `own`: it writes the dump of a
/// crash of `own` and ends after its last client, so it outlives `own` by a moment on purpose.
#[must_use]
pub fn own_crash_handler(process: &OwnProcess, own: u32) -> bool {
    process.parent == own && process.role == ProcessRole::Crashpad
}

/// What in `list` holds the folder for the process `except` (the updater, the app): everything
/// else.
#[must_use]
pub fn holders(list: &[OwnProcess], except: u32) -> Vec<&OwnProcess> {
    list.iter()
        .filter(|process| process.pid != except)
        .collect()
}

/// `process` for a person: its role, its id and its program below `folder`.
#[must_use]
pub fn describe(process: &OwnProcess, folder: &Path) -> String {
    let below = process.image.strip_prefix(folder).map_or_else(
        |_| {
            process
                .image
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        },
        |below| {
            below
                .components()
                .map(|component| component.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        },
    );
    format!("{}, pid {}, {below}", process.role.label(), process.pid)
}

/// Every process of `list`, described ([`describe`]) and joined with `; `.
#[must_use]
pub fn describe_all(list: &[&OwnProcess], folder: &Path) -> String {
    list.iter()
        .map(|process| describe(process, folder))
        .collect::<Vec<_>>()
        .join("; ")
}

/// What [`end_leftovers`] found and did.
#[derive(Debug, Default)]
pub struct Leftovers {
    /// The CEF children that were still running after the wait and were ended.
    pub ended: Vec<OwnProcess>,
    /// The CEF children that could not be ended, with the reason.
    pub failed: Vec<(OwnProcess, String)>,
    /// What else runs from the folder and is left alone: a bridge, another window, the sidecar.
    pub running: Vec<OwnProcess>,
}

/// At the end of the browser process: waits up to `grace` for its CEF children running from
/// `folder` to end by themselves ([`leftover_children`]), then ends the ones left, and reports
/// them with everything else that still runs from the folder, its own crash handler
/// left out. Only Windows ends a process; elsewhere the folder is listed once, without a wait.
///
/// # Errors
///
/// The processes cannot be listed.
pub fn end_leftovers(folder: &Path, grace: Duration) -> io::Result<Leftovers> {
    let end = platform::CAN_END
        .then_some(|process: &OwnProcess| platform::end(process.pid, &process.image));
    sweep(|| processes_in(folder), std::process::id(), grace, end)
}

/// [`end_leftovers`] for the browser process `own` over `list`; without `end` (no system to end
/// a process on) it lists once and waits not, a CEF child still running counted as running.
pub(crate) fn sweep<L, E>(
    mut list: L,
    own: u32,
    grace: Duration,
    mut end: Option<E>,
) -> io::Result<Leftovers>
where
    L: FnMut() -> io::Result<Vec<OwnProcess>>,
    E: FnMut(&OwnProcess) -> io::Result<()>,
{
    let until = Instant::now() + grace;
    loop {
        let listed = list()?;
        let left: Vec<OwnProcess> = match end {
            Some(_) => leftover_children(&listed, own)
                .into_iter()
                .cloned()
                .collect(),
            None => Vec::new(),
        };
        if left.is_empty() || Instant::now() >= until {
            let mut report = Leftovers {
                running: listed
                    .iter()
                    .filter(|process| {
                        process.pid != own
                            && !left.contains(process)
                            && !own_crash_handler(process, own)
                    })
                    .cloned()
                    .collect(),
                ..Leftovers::default()
            };
            if let Some(end) = end.as_mut() {
                for process in left {
                    match end(&process) {
                        Ok(()) => report.ended.push(process),
                        Err(error) => report.failed.push((process, error.to_string())),
                    }
                }
            }
            return Ok(report);
        }
        std::thread::sleep(POLL);
    }
}

#[cfg(test)]
#[path = "own_tests.rs"]
mod tests;
