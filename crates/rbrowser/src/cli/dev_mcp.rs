//! `--dev-mcp` (RB-099-33): a coding agent's own rBrowser switches its MCP server on without a
//! person's click - for this run only, never written into a setting - and only where nothing of
//! the person's can be reached. The program has to run in the portable mode from the dev copy
//! `%LOCALAPPDATA%\rbrowser-dev` (`scripts/agent-instance.sh` stages it, so its settings, trust
//! store, instance files and logs live in its own `data\`), and the project has to lie below
//! `tests/fixtures/` of an rBrowser checkout. Anything else is refused before any window opens
//! ([`super::exit::USAGE`]). The flag grants no workspace trust and changes no setting: trust
//! stays a person's decision, `mcp.enabled` the person's switch (the owner's decision of
//! 2026-11-27).

use std::ffi::OsStr;
use std::path::{Component, Path};
use std::sync::atomic::{AtomicBool, Ordering};

/// The dev copy's folder below `%LOCALAPPDATA%` (`scripts/run-windows.sh`,
/// `scripts/agent-instance.sh`).
pub const DEV_DIR: &str = "rbrowser-dev";
/// The file that marks an rBrowser checkout, below its root.
const CHECKOUT_MARKER: &str = "crates/rbrowser/Cargo.toml";

/// Set once by [`apply`] when the check passed; the MCP server runs while it is set.
static FORCED: AtomicBool = AtomicBool::new(false);

/// Why `--dev-mcp` was refused. The texts name what is needed, never a path of this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The program is not the dev copy in the portable mode.
    #[error(
        "--dev-mcp runs only from the dev copy %LOCALAPPDATA%\\rbrowser-dev in the portable mode (scripts/agent-instance.sh stages it)"
    )]
    NotDevCopy,
    /// The project is not below `tests/fixtures/` of an rBrowser checkout.
    #[error("--dev-mcp needs a project below tests/fixtures/ of an rBrowser checkout")]
    NotFixture,
}

/// Whether `--dev-mcp` passed its check in this process: the MCP server then runs whatever
/// `mcp.enabled` says.
pub fn forced() -> bool {
    FORCED.load(Ordering::Relaxed)
}

/// The check: `portable` is the portable root of the running program (`None` outside the
/// portable mode), `local_app_data` the `%LOCALAPPDATA%` of this process, `project` the launch's
/// project root (absolute), `is_file` the file system's answer.
pub fn check(
    portable: Option<&Path>,
    local_app_data: Option<&OsStr>,
    project: Option<&Path>,
    is_file: impl Fn(&Path) -> bool,
) -> Result<(), Refusal> {
    let local = local_app_data
        .map(|dir| normal(&dir.to_string_lossy()))
        .filter(|dir| !dir.is_empty())
        .ok_or(Refusal::NotDevCopy)?;
    let portable = portable.ok_or(Refusal::NotDevCopy)?;
    if normal(&portable.to_string_lossy()) != format!("{local}/{DEV_DIR}") {
        return Err(Refusal::NotDevCopy);
    }
    let project = project.ok_or(Refusal::NotFixture)?;
    if project
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err(Refusal::NotFixture);
    }
    let below_fixtures = project.ancestors().skip(1).any(|folder| {
        let Some(tests) = folder.parent() else {
            return false;
        };
        named(folder, "fixtures")
            && named(tests, "tests")
            && tests
                .parent()
                .is_some_and(|checkout| is_file(&checkout.join(CHECKOUT_MARKER)))
    });
    if below_fixtures {
        Ok(())
    } else {
        Err(Refusal::NotFixture)
    }
}

/// The launch's step: with `--dev-mcp`, the check in this process's surroundings. Passed, the
/// MCP server is on for this run; refused, the launch ends with [`super::exit::USAGE`].
pub fn apply(flag: bool, project: Option<&Path>) -> Result<(), i32> {
    if !flag {
        return Ok(());
    }
    let portable = rb_config::portable_root();
    let local = std::env::var_os("LOCALAPPDATA");
    match check(
        portable.as_deref(),
        local.as_deref(),
        project,
        Path::is_file,
    ) {
        Ok(()) => {
            FORCED.store(true, Ordering::Relaxed);
            tracing::warn!(
                "--dev-mcp: the MCP server is on for this run (the dev copy, a fixture project); no setting changed, no trust granted"
            );
            Ok(())
        }
        Err(refusal) => {
            tracing::error!("{refusal}");
            eprintln!("rbrowser: {refusal}");
            Err(super::exit::USAGE)
        }
    }
}

/// A Windows path for comparing: forward slashes, no verbatim prefix, no trailing separator,
/// ASCII lower case (Windows compares folder names that way).
fn normal(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    let plain = slashed.strip_prefix("//?/").unwrap_or(&slashed);
    plain.trim_end_matches('/').to_ascii_lowercase()
}

/// Whether the last part of `path` is `name`, in any case.
fn named(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|part| part.to_string_lossy().eq_ignore_ascii_case(name))
}

#[cfg(test)]
#[path = "dev_mcp_tests.rs"]
mod tests;
