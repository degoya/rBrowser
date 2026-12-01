//! The very end of the browser process (RB-099-32): after `CefShutdown` nothing of this process
//! may keep the program folder locked. CEF's children end by themselves once their browser is
//! gone; one still running after [`GRACE`] is ended ([`rb_process::own::end_leftovers`], on
//! Windows). Its own crash handler ends after its last client on its own. What else still runs
//! from the folder - an MCP bridge an MCP client keeps for its session, another window - is left
//! alone and named in the log, so the diagnostics say what keeps the folder in use - from the copy
//! of an own CEF runtime the installation's folder as well (RB-100-11).

use std::path::{Path, PathBuf};
use std::time::Duration;

use rb_process::OwnProcess;
use rb_process::own::{describe, describe_all, end_leftovers};

/// How long CEF's children get to end by themselves.
const GRACE: Duration = Duration::from_secs(3);

/// Ends what CEF left running of this process and logs what else runs from its folder.
pub fn end() {
    let Some(folder) = program_folder() else {
        return;
    };
    let report = match end_leftovers(&folder, GRACE) {
        Ok(report) => report,
        Err(error) => {
            tracing::debug!(%error, "the processes of the program folder cannot be listed");
            return;
        }
    };
    for process in &report.ended {
        tracing::warn!(process = %describe(process, &folder), "a CEF child outlived the end and was ended");
    }
    for (process, why) in &report.failed {
        tracing::warn!(process = %describe(process, &folder), %why, "a CEF child outlived the end");
    }
    if !report.running.is_empty() {
        let running: Vec<&OwnProcess> = report.running.iter().collect();
        tracing::info!(
            running = %describe_all(&running, &folder),
            "still running from the program folder, which stays in use until they end"
        );
    }
    // From the copy of an own CEF runtime (RB-100-11), the installation's folder is named too.
    if let Some(installed) = rb_util::program::exe()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .filter(|installed| *installed != folder)
        && let Ok(list) = rb_process::processes_in(&installed)
        && !list.is_empty()
    {
        let running: Vec<&OwnProcess> = list.iter().collect();
        tracing::info!(
            running = %describe_all(&running, &installed),
            "still running from the installation's folder"
        );
    }
}

/// The folder of this program.
fn program_folder() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
}
