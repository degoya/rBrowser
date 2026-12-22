//! `config_set` and the breakpoint tools on disk: one change of the project files at a time,
//! under the settings window's one-change lock (RB-100-71), checked as the settings window
//! checks a change and in effect at once.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use rb_config::ConfigFile;
use rb_mcp::{ConfigChange, ConfigFiles, ConfigScope, ToolFailure};
use serde_json::Value;

use super::backend::{check_failure, file_of};
use crate::cdp::lock;
use crate::control::Core;
use crate::project::read_or_empty;
use crate::settings_window::{ONE_CHANGE, user_file, write};

/// The files of the project at `root` inside one change; `wrote` once one was written.
struct ProjectFiles {
    root: PathBuf,
    wrote: Cell<bool>,
}

/// A config file that does not read, as the tool answers it.
fn unreadable(error: rb_config::ConfigError) -> ToolFailure {
    ToolFailure::new("config.error.parse", error.to_string())
}

fn read(root: &Path, file: ConfigFile) -> Result<Value, ToolFailure> {
    read_or_empty(&file.path(root)).map_err(unreadable)
}

impl ConfigFiles for ProjectFiles {
    fn read(&self, scope: ConfigScope) -> Result<Value, ToolFailure> {
        read(&self.root, file_of(scope))
    }

    fn write(&self, scope: ConfigScope, document: &Value) -> Result<(), ToolFailure> {
        let file = file_of(scope);
        if !user_file::writable(&file.path(&self.root)) {
            return Err(ToolFailure::new(
                "settings.rejected.not_saved",
                "the config file cannot be read, so it is not written over",
            ));
        }
        let checked = match file {
            ConfigFile::Project => {
                let local = read(&self.root, ConfigFile::Local)?;
                write::validate_project(document, Some(&local), "")
            }
            ConfigFile::Local => {
                let project = read(&self.root, ConfigFile::Project)?;
                write::validate_project(&project, Some(document), "")
            }
        };
        checked.map_err(|issues| check_failure(&issues))?;
        rb_config::write_config_file(&self.root, file, document)
            .map_err(|error| ToolFailure::new("settings.rejected.not_saved", error.to_string()))?;
        self.wrote.set(true);
        Ok(())
    }
}

/// Runs `change` over the files of `core`'s project, never beside another change of them; what
/// it wrote is in effect at once, with or without the watcher (RB-094-23).
pub fn change(core: Option<&Core>, change: ConfigChange<'_>) -> Result<Value, ToolFailure> {
    let (core, root) = core
        .and_then(|core| Some((core, core.host().project_root()?)))
        .ok_or_else(|| ToolFailure::new("settings.rejected.no_project", "no project is open"))?;
    let _one_at_a_time = lock(&ONE_CHANGE);
    let files = ProjectFiles {
        root,
        wrote: Cell::new(false),
    };
    let answer = change(&files);
    if files.wrote.get() {
        crate::project_reload::after_write(core);
    }
    answer
}

#[cfg(test)]
#[path = "config_files_tests.rs"]
mod tests;
