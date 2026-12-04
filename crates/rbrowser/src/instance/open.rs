//! "Open Project..." and "New Project..." (RB-100-21): a project folder from the app itself, so
//! rBrowser started without one (from the Finder, the Dock or the Start menu) does not need a
//! terminal. `project.open` asks for a folder with the native dialog: a folder with
//! `.rbrowser/config.json` starts rBrowser on it ([`super::recent::start`], one instance per
//! project), any other becomes a new project - the setup wizard's project step with that folder
//! chosen. `project.new` opens that step without a folder. Both are a person's: no MCP tool, and
//! MCP is refused ([`refuse_mcp`]).

use std::path::{Path, PathBuf};

use rb_commands::CommandError;
use rb_ipc::{CoreToShell, Notification, NotificationLevel, PathKind};
use serde_json::{Value, json};

use crate::control::Core;
use crate::first_run;
use crate::host::ui::PathPick;

/// The id of "Open Project...".
pub const OPEN: &str = "project.open";
/// The id of "New Project...".
pub const NEW: &str = "project.new";
/// Why neither has an MCP tool.
pub const MCP_OMITTED: &str = rb_commands::builtin_features::PROJECT_FOLDER_OMITTED;
/// The i18n key of the folder dialog's title.
pub const TITLE_KEY: &str = "project.open_title";
/// The i18n key of the notice when a chosen folder could not be opened (its name is no text, or
/// the wizard refused it).
pub const NOT_OPENED_KEY: &str = "project.error.notOpened";

/// What a chosen folder leads to.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// A project: rBrowser starts on it.
    Start(PathBuf),
    /// No project yet: the setup wizard's project step, with the folder chosen.
    NewProject(PathBuf),
}

/// Refuses any argument: the commands take none (`null` or `{}`).
///
/// # Errors
///
/// [`CommandError::InvalidArgs`] for anything else.
pub fn no_args(args: &Value) -> Result<(), CommandError> {
    match args {
        Value::Null => Ok(()),
        Value::Object(map) if map.is_empty() => Ok(()),
        _ => Err(CommandError::InvalidArgs("takes no arguments".to_owned())),
    }
}

/// What `folder` leads to: a project when it holds `.rbrowser/config.json`.
#[must_use]
pub fn next(folder: &Path) -> Next {
    let config = folder
        .join(rb_config::CONFIG_DIR)
        .join(rb_config::CONFIG_FILE);
    if config.is_file() {
        Next::Start(folder.to_path_buf())
    } else {
        Next::NewProject(folder.to_path_buf())
    }
}

/// Runs `project.open`: asks for a folder; a cancel opens nothing.
///
/// # Errors
///
/// [`CommandError::InvalidArgs`] for any argument.
pub fn open(core: &Core, args: &Value) -> Result<Value, CommandError> {
    no_args(args)?;
    let weak = core.arc().map(|core| std::sync::Arc::downgrade(&core));
    let pick = PathPick {
        kind: PathKind::Folder,
        title: rb_i18n::t(TITLE_KEY),
        save_as: None,
    };
    core.ui().pick_path(
        pick,
        Box::new(move |chosen| {
            let (Some(folder), Some(core)) = (chosen, weak.and_then(|weak| weak.upgrade())) else {
                return;
            };
            let result = match next(&folder) {
                Next::Start(root) => super::recent::start(&root),
                // With the wizard off, the folder opens as a project without a config, whose
                // settings write one.
                Next::NewProject(folder) if !core.user_settings().ui.first_run_wizard => {
                    super::recent::start(&folder)
                }
                Next::NewProject(folder) => wizard(&core, Some(&folder)).map(drop),
            };
            if let Err(error) = result {
                tracing::warn!(%error, "the chosen folder was not opened");
                core.notify(failed(&error));
            }
        }),
    );
    Ok(Value::Null)
}

/// Runs `project.new`: the setup wizard's project step.
///
/// # Errors
///
/// [`CommandError::InvalidArgs`] for any argument; the wizard's own refusal while it is off.
pub fn new_project(core: &Core, args: &Value) -> Result<Value, CommandError> {
    no_args(args)?;
    wizard(core, None)
}

/// The setup wizard at its project step, with `folder` chosen when given.
fn wizard(core: &Core, folder: Option<&Path>) -> Result<Value, CommandError> {
    let mut args = json!({ "step": first_run::PROJECT_STEP });
    if let Some(folder) = folder {
        // Never a lossy name: it would name another folder.
        let text = folder
            .to_str()
            .ok_or_else(|| CommandError::InvalidArgs("the folder's name is no text".to_owned()))?;
        args["folder"] = Value::from(text);
    }
    first_run::open(core, &args)
}

/// The notice of a failure after the dialog: the error's i18n key when it is one.
fn failed(error: &CommandError) -> CoreToShell {
    let key = match error {
        CommandError::Failed(key) => key.clone(),
        _ => NOT_OPENED_KEY.to_owned(),
    };
    CoreToShell::Notification(Notification {
        level: NotificationLevel::Error,
        message_key: key,
        args: Default::default(),
        settings_key: None,
    })
}

/// Refuses both commands to an MCP client: the folder is a person's choice.
///
/// # Errors
///
/// [`CommandError::Failed`] for [`OPEN`] and [`NEW`].
pub fn refuse_mcp(id: &str) -> Result<(), CommandError> {
    if id == OPEN || id == NEW {
        return Err(CommandError::Failed(format!("{id}: {MCP_OMITTED}")));
    }
    Ok(())
}

#[cfg(test)]
#[path = "open_tests.rs"]
mod tests;
