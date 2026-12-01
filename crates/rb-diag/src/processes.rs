//! The entry `processes.json` of the diagnostics ZIP (RB-099-32): what runs from rBrowser's
//! program folder when the ZIP is made - the window, CEF's children, the sidecar, an MCP bridge
//! an MCP client keeps running - by role, id, parent and program below the folder. After the
//! window closed, a process listed here is what keeps the folder from being replaced. No command
//! line goes in: it carries the person's paths and switches.

use std::path::Path;

use rb_process::OwnProcess;
use serde_json::{Value, json};

/// The entry of the processes.
pub const PROCESSES_ENTRY: &str = "processes.json";

/// What runs from the folder of this program now. When it runs from the copy of an own CEF
/// runtime (RB-100-11), the copy's folder and the installation's are listed both:
/// `{ "copy": [...], "installation": [...] }`.
#[must_use]
pub fn current() -> Value {
    let Some(folder) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    else {
        return json!({ "error": "the program's folder is not known" });
    };
    let running = entry(rb_process::processes_in(&folder), &folder);
    match rb_util::program::exe()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .filter(|installed| *installed != folder)
    {
        Some(installed) => json!({
            "copy": running,
            "installation": entry(rb_process::processes_in(&installed), &installed),
        }),
        None => running,
    }
}

/// The entry for a listing of `folder`: the processes, or why there are none.
#[must_use]
pub fn entry(listing: std::io::Result<Vec<OwnProcess>>, folder: &Path) -> Value {
    match listing {
        Ok(list) => listed(&list, folder),
        Err(error) => json!({ "error": error.to_string() }),
    }
}

/// The processes of `list`, their programs below `folder`.
#[must_use]
pub fn listed(list: &[OwnProcess], folder: &Path) -> Value {
    Value::Array(
        list.iter()
            .map(|process| {
                let program = process.image.strip_prefix(folder).map_or_else(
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
                            .map(|part| part.as_os_str().to_string_lossy().into_owned())
                            .collect::<Vec<_>>()
                            .join("/")
                    },
                );
                json!({
                    "pid": process.pid,
                    "parent": process.parent,
                    "role": process.role.id(),
                    "program": program,
                    "what": process.role.label(),
                })
            })
            .collect(),
    )
}

#[cfg(test)]
#[path = "processes_tests.rs"]
mod tests;
