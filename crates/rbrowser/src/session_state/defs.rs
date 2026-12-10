//! The commands of a session's login state for the one registry (RB-094-08):
//! `session.state_export` (`Leader E W`, write) and `session.state_import` (`Leader E I`), in
//! the Environments group beside `session.assign` and `session.clear`; a person's, never MCP's.

use std::sync::Arc;

use rb_commands::{
    Binding, Chord, CommandDef, CommandError, CommandId, CommandRegistry, Group, Key, McpCoverage,
};

use crate::basic_auth::SECRETS_OMITTED;
use crate::control::Core;

/// Write the login state of a session to `.rbrowser/out/state/<session>.json`.
pub const EXPORT: &str = "session.state_export";
/// Load a login state file into a session.
pub const IMPORT: &str = "session.state_import";

/// Id and the keys after the leader.
const ROWS: [(&str, [char; 2]); 2] = [(EXPORT, ['E', 'W']), (IMPORT, ['E', 'I'])];

/// The definitions; title key `commands.<id>`.
pub fn definitions() -> Result<Vec<CommandDef>, CommandError> {
    ROWS.iter()
        .map(|(id, keys)| {
            Ok(CommandDef {
                id: CommandId::new(id)?,
                title_key: format!("commands.{id}"),
                group: Group::Environments,
                default_bindings: vec![Binding::Leader(Chord {
                    keys: keys.iter().map(|key| Key::Char(*key)).collect(),
                })],
                mcp: McpCoverage::Omitted(SECRETS_OMITTED.to_owned()),
            })
        })
        .collect()
}

/// Registers both commands with `registry`; returns what the registry refused.
pub fn register(registry: &mut CommandRegistry, core: &Arc<Core>) -> Vec<CommandError> {
    crate::commands::register_all(registry, core, definitions(), |core, id, args| {
        super::run(core, id, &args)
    })
}

#[cfg(test)]
#[path = "defs_tests.rs"]
mod tests;
