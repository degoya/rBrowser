//! The commands of the grid (RB-010-04): their definitions for the command registry
//! (RB-010-17) and what they do. Each is reachable through a leader chord; none has an MCP tool
//! of its own (RB-030-01): zoom and keyboard focus are the person's view of the grid, and the
//! config reloads by itself when its file changes (`config_get` reads it).
//!
//! It also holds what every feature's commands share (RB-100-41): [`register_all`] puts a
//! feature's definitions into the registry, [`parse_args`] reads a command's arguments, and
//! [`window_closed`] is the answer of a command that runs after the window closed.

use std::sync::{Arc, Weak};

use rb_commands::{
    Binding, Chord, CommandDef, CommandError, CommandId, CommandRegistry, Group, Handler, Key,
    McpCoverage,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::host::Host;

/// Why the zoom commands have no MCP tool.
const ZOOM_OMITTED: &str = "ui-only: grid zoom";
/// Why the focus commands have no MCP tool.
const FOCUS_OMITTED: &str = "ui-only: keyboard focus between views";

/// `(id, group, keys after the leader, why no MCP tool)` of every command. `V F`, `V N` and
/// `V P` belong to `view.forward`, `view.navigate` and the palette (`rb_commands::builtin`).
const COMMANDS: [(&str, Group, [char; 2], &str); 6] = [
    ("view.zoom_fit_all", Group::View, ['V', 'Z'], ZOOM_OMITTED),
    ("view.zoom_in", Group::View, ['V', 'I'], ZOOM_OMITTED),
    ("view.zoom_out", Group::View, ['V', 'O'], ZOOM_OMITTED),
    ("view.focus_next", Group::View, ['V', ']'], FOCUS_OMITTED),
    ("view.focus_prev", Group::View, ['V', '['], FOCUS_OMITTED),
    (
        "app.reload_config",
        Group::Settings,
        [',', 'R'],
        "ui-only: the watcher reloads the config; config_get reads it",
    ),
];

/// The definitions: title key `commands.<id>`, one leader chord each.
pub fn definitions() -> Result<Vec<CommandDef>, CommandError> {
    COMMANDS
        .iter()
        .map(|(id, group, keys, omitted)| {
            Ok(CommandDef {
                id: CommandId::new(id)?,
                title_key: format!("commands.{id}"),
                group: *group,
                default_bindings: vec![Binding::Leader(Chord {
                    keys: keys.iter().map(|key| Key::Char(*key)).collect(),
                })],
                mcp: McpCoverage::Omitted((*omitted).to_owned()),
            })
        })
        .collect()
}

/// Runs the command `id` on `host`.
pub fn run(host: &Host, id: &str, _args: Value) -> Result<Value, CommandError> {
    let failed = |error: rb_engine::EngineError| CommandError::Failed(error.to_string());
    match id {
        "view.zoom_fit_all" => host.zoom_fit_all(),
        "view.zoom_in" => host.zoom_active(true).map_err(failed)?,
        "view.zoom_out" => host.zoom_active(false).map_err(failed)?,
        "view.focus_next" => return Ok(json!({ "view": host.focus_step(true).map_err(failed)? })),
        "view.focus_prev" => return Ok(json!({ "view": host.focus_step(false).map_err(failed)? })),
        "app.reload_config" => reload_config(host).map_err(CommandError::Failed)?,
        other => return Err(CommandError::UnknownCommand(other.to_owned())),
    }
    Ok(Value::Null)
}

/// Reads the project config again and applies it; views whose cell keeps its breakpoint stay.
/// The files read are remembered as applied (`project_reload::reload`, RB-094-23).
pub fn reload_config(host: &Host) -> Result<(), String> {
    crate::project_reload::reload(host)
}

/// Registers every command with `registry`; returns what the registry refused.
pub fn register(registry: &mut CommandRegistry, host: &Arc<Host>) -> Vec<CommandError> {
    register_all(registry, host, definitions(), |host, id, args| {
        run(host, id, args)
    })
}

/// The text of a command that runs after the window closed.
pub const WINDOW_CLOSED: &str = "the window is closed";

/// The answer of a command that runs after the window closed.
pub fn window_closed() -> CommandError {
    CommandError::Failed(WINDOW_CLOSED.to_owned())
}

/// Reads a command's arguments as `T` without copying them; what does not fit is
/// `InvalidArgs` with serde's text.
pub fn parse_args<T: DeserializeOwned>(args: &Value) -> Result<T, CommandError> {
    T::deserialize(args).map_err(|error| CommandError::InvalidArgs(error.to_string()))
}

/// Registers every one of `definitions` with `registry`, each running `run(owner, id, args)`
/// while `owner` lives and answering [`window_closed`] after; returns the definitions' error or
/// what the registry refused.
pub fn register_all<T, F>(
    registry: &mut CommandRegistry,
    owner: &Arc<T>,
    definitions: Result<Vec<CommandDef>, CommandError>,
    run: F,
) -> Vec<CommandError>
where
    T: Send + Sync + 'static,
    F: Fn(&Arc<T>, &str, Value) -> Result<Value, CommandError> + Send + Sync + 'static,
{
    let definitions = match definitions {
        Ok(definitions) => definitions,
        Err(error) => return vec![error],
    };
    let run = Arc::new(run);
    definitions
        .into_iter()
        .filter_map(|def| {
            let handler = shared_handler(Arc::downgrade(owner), def.id.as_str(), Arc::clone(&run));
            registry.register(def, handler).err()
        })
        .collect()
}

/// The handler of the command `id`: `run(owner, id, args)` while `owner` lives,
/// [`window_closed`] after.
pub fn handler<T, F>(owner: Weak<T>, id: &str, run: F) -> Handler
where
    T: Send + Sync + 'static,
    F: Fn(&Arc<T>, &str, Value) -> Result<Value, CommandError> + Send + Sync + 'static,
{
    shared_handler(owner, id, Arc::new(run))
}

/// [`handler`] with a `run` several handlers share.
fn shared_handler<T, F>(owner: Weak<T>, id: &str, run: Arc<F>) -> Handler
where
    T: Send + Sync + 'static,
    F: Fn(&Arc<T>, &str, Value) -> Result<Value, CommandError> + Send + Sync + 'static,
{
    let id = id.to_owned();
    Arc::new(move |args: Value| {
        let owner = owner.upgrade().ok_or_else(window_closed)?;
        run(&owner, id.as_str(), args)
    })
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
