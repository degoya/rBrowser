//! `rbrowser-mcp`'s run: the command line, where the bridge is ([`crate::layout`]), the project
//! ([`crate::project`]), `mcp.stdioAutoStart` ([`crate::autostart`]) and the forward
//! (`rb_mcp::stdio`, RB-030-02) - with the same exit codes as `rbrowser mcp`. The bridge ends
//! with its client: stdin ends when the client closes it or goes, and the window the auto start
//! opens never holds the client's pipes (`rb_process::keep_std_handles_to_self`, RB-099-32).
//!
//! Nothing here writes a log: the forward's own lines go to no subscriber, and what reaches
//! stderr names the project, the folder or the reason - never the token of the instance file.

use std::ffi::OsStr;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use rb_mcp::stdio::{Locator, StdioError};

use crate::args::{self, Invocation};
use crate::autostart;
use crate::layout::{self, Located};
use crate::project::{self, Surroundings};

/// The exit codes, those of `rbrowser mcp` (`rbrowser`'s `cli::exit`).
pub mod exit {
    /// The client closed stdin.
    pub const OK: i32 = 0;
    /// stdin or stdout failed, or the bridge cannot find its folders.
    pub const FAILED: i32 = 1;
    /// The command line is wrong, or several instances run and no project was given.
    pub const USAGE: i32 = 2;
    /// No instance was reached while the client was connected.
    pub const NO_INSTANCE: i32 = 3;
    /// The project folder does not exist.
    pub const NO_PROJECT: i32 = 4;
}

/// The program's `main`: the exit code.
pub fn main_code() -> i32 {
    rb_process::keep_std_handles_to_self();
    let project = match args::parse(std::env::args_os().skip(1)) {
        Ok(Invocation::Help) => {
            print!("{}", args::USAGE);
            return exit::OK;
        }
        Ok(Invocation::Version) => {
            println!("rbrowser-mcp {}", env!("CARGO_PKG_VERSION"));
            return exit::OK;
        }
        Ok(Invocation::Bridge { project }) => project,
        Err(message) => {
            eprintln!("rbrowser-mcp: {message}");
            return exit::USAGE;
        }
    };
    let Some(located) = locate_here() else {
        eprintln!("rbrowser-mcp: no local folder (LOCALAPPDATA is not set)");
        return exit::FAILED;
    };
    let cwd = std::env::current_dir().unwrap_or_default();
    let surroundings =
        Surroundings::new(&cwd, cfg!(windows), std::env::var("WSL_DISTRO_NAME").ok());
    let stdin = std::io::stdin();
    bridge(
        project.as_deref(),
        &surroundings,
        &located,
        stdin.lock(),
        std::io::stdout().lock(),
    )
}

/// This program's folders: as the app's copy, else beside the program.
fn locate_here() -> Option<Located> {
    let own = std::env::current_exe().ok()?;
    layout::locate_copy(&own).or_else(|| {
        layout::locate_beside(
            &own,
            cfg!(windows),
            rb_config::local_dir(),
            rb_config::user_settings_path(),
        )
    })
}

/// Forwards `input` and `output` for the project `given` (else the one found in
/// `surroundings`) to the instance under `located.local`, starting it first when
/// `mcp.stdioAutoStart` asks for it; the exit code.
pub fn bridge(
    given: Option<&OsStr>,
    surroundings: &Surroundings,
    located: &Located,
    input: impl BufRead,
    output: impl Write,
) -> i32 {
    let root = match project::root(given, surroundings) {
        Ok(root) => root,
        Err((code, message)) => {
            eprintln!("rbrowser-mcp: {message}");
            return code;
        }
    };
    let shown = root.as_ref().map(|root| root.display().to_string());
    // No key: every instance file of the folder is read and held to the project by its root.
    let locator = Locator::new(&located.local, None, shown.as_deref());
    if let Some(root) = root.as_deref()
        && let Some(program) = auto_start_program(root, located)
        && matches!(locator.find(), Err(StdioError::NoInstance(_)))
    {
        autostart::start_and_wait(&program, root, &locator);
    }
    match rb_mcp::stdio::forward(|| locator.find(), input, output) {
        Ok(()) => exit::OK,
        Err(error) => {
            eprintln!("rbrowser-mcp: {error}");
            exit_code(&error)
        }
    }
}

/// The program the bridge starts for `root` when none runs: only with the user's
/// `mcp.stdioAutoStart` and `mcp.enabled`, and only one that exists.
pub(crate) fn auto_start_program(root: &Path, located: &Located) -> Option<PathBuf> {
    let program = located.program.as_deref().filter(|path| path.is_file())?;
    let settings = located
        .settings
        .as_deref()
        .and_then(|path| rb_config::load_user_settings(path).ok())?;
    autostart::wanted(&settings.mcp, Some(root)).then(|| program.to_path_buf())
}

/// The exit code of a failed forward.
#[must_use]
pub fn exit_code(error: &StdioError) -> i32 {
    match error {
        StdioError::NoInstance(_) => exit::NO_INSTANCE,
        StdioError::Several(_) => exit::USAGE,
        StdioError::Io(_) => exit::FAILED,
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
