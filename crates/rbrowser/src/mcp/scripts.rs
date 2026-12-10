//! MCP code mode in the app (RB-098-01): `rb-script`'s sandbox behind rb-mcp's
//! [`ScriptRunner`], and the command `mcp.run_script` (`Leader X J`), which in the shell only
//! opens the setting `mcp.scripts.enabled` - agents run scripts with `script_run`, a person
//! decides whether they may. The same sandbox parses the saved scripts for their catalogue
//! ([`checker`], RB-110-21), and `mcp.open_scripts_folder` (`Leader X Y`) opens their folder.
//!
//! The engine component compiles once per process, at the first script, off the async workers;
//! each run gets a fresh instance with [`MEMORY_BYTES`] of memory and the run's deadline, at
//! most [`MAX_CONCURRENT`] at once.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use rb_commands::{
    Binding, Chord, CommandDef, CommandError, CommandId, CommandRegistry, Group, Key, McpCoverage,
};
use rb_mcp::scripts::saved::DEFAULT_DIR;
use rb_mcp::scripts::{ENABLED_KEY, ScriptRequest, ScriptRunner, ScriptStop, ScriptTools, TOOL};
use rb_script::{Limits, RunError, Sandbox};
use rb_util::fs::relative;
use serde_json::{Value, json};
use tokio::sync::{OnceCell, Semaphore};

use super::saved_files::scripts_dir;
use super::saved_scripts::SyntaxCheck;
use crate::control::Core;

/// `mcp.run_script`.
pub const RUN_SCRIPT: &str = "mcp.run_script";
/// Its keys after the leader.
const KEYS: [char; 2] = ['X', 'J'];
/// `mcp.open_scripts_folder` (RB-110-21).
pub const OPEN_FOLDER: &str = "mcp.open_scripts_folder";
/// Its keys after the leader.
const OPEN_KEYS: [char; 2] = ['X', 'Y'];
/// How long the parse of one saved script may take.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(5);
/// The memory of one run's engine instance.
pub const MEMORY_BYTES: usize = 256 << 20;
/// How many scripts run at once; more wait (within their time) so memory stays bounded.
pub const MAX_CONCURRENT: usize = 2;

/// The commands' definitions: MCP reaches `mcp.run_script`'s function as `script_run`;
/// `mcp.open_scripts_folder` opens a folder in the person's file manager.
///
/// # Errors
///
/// An id does not parse (a test holds them).
pub fn definitions() -> Result<Vec<CommandDef>, CommandError> {
    let leader = |keys: [char; 2]| {
        vec![Binding::Leader(Chord {
            keys: keys.iter().map(|key| Key::Char(*key)).collect(),
        })]
    };
    Ok(vec![
        CommandDef {
            id: CommandId::new(RUN_SCRIPT)?,
            title_key: format!("commands.{RUN_SCRIPT}"),
            group: Group::Plugins,
            default_bindings: leader(KEYS),
            mcp: McpCoverage::Covered(TOOL.to_owned()),
        },
        CommandDef {
            id: CommandId::new(OPEN_FOLDER)?,
            title_key: format!("commands.{OPEN_FOLDER}"),
            group: Group::Plugins,
            default_bindings: leader(OPEN_KEYS),
            mcp: McpCoverage::Omitted(
                "opens the file manager; tools/list names each saved script's file".to_owned(),
            ),
        },
    ])
}

/// Registers the commands with `registry`; returns what the registry refused.
/// `mcp.run_script` opens the settings at `mcp.scripts.enabled`.
pub fn register(registry: &mut CommandRegistry, core: &Arc<Core>) -> Vec<CommandError> {
    crate::commands::register_all(registry, core, definitions(), |core, id, _| {
        if id == OPEN_FOLDER {
            return open_folder(core);
        }
        core.run_command(
            crate::settings_window::OPEN_COMMAND,
            json!({ "key": ENABLED_KEY }),
        )?;
        Ok(Value::Null)
    })
}

/// `mcp.open_scripts_folder`: the folder of `mcp.scripts.dir` in the file manager
/// ([`folder_to_open`]).
fn open_folder(core: &Core) -> Result<Value, CommandError> {
    let root = core
        .host()
        .project_root()
        .ok_or_else(|| CommandError::Failed(rb_i18n::t("errors.no_project")))?;
    let dir = core.user_settings().mcp.scripts.dir;
    let folder = folder_to_open(&root, &dir).map_err(CommandError::Failed)?;
    rb_diag::reveal(&folder).map_err(|error| CommandError::Failed(error.to_string()))?;
    Ok(json!({ "path": folder.display().to_string() }))
}

/// The folder `dir` of `root` to open. `.rbrowser/scripts` is made when it is not there: the
/// trust hash counts its entries, not the folder, so an empty one changes no decision. A folder
/// inside it is not made - the hash counts it, and the workspace would ask for trust again -
/// and its absence is the error.
fn folder_to_open(root: &Path, dir: &str) -> Result<PathBuf, String> {
    let folder = scripts_dir(root, dir).map_err(|failure| failure.message)?;
    if folder.is_dir() {
        return Ok(folder);
    }
    if folder != root.join(DEFAULT_DIR) {
        return Err(rb_i18n::t_with(
            "errors.scripts.folder_missing",
            &[("folder", &relative(root, &folder))],
        ));
    }
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    Ok(folder)
}

/// The process's script sandbox.
#[must_use]
pub fn runner() -> Arc<dyn ScriptRunner> {
    wasm() as Arc<dyn ScriptRunner>
}

/// The process's script sandbox as the saved scripts' parse.
#[must_use]
pub fn checker() -> Arc<dyn SyntaxCheck> {
    wasm() as Arc<dyn SyntaxCheck>
}

fn wasm() -> Arc<WasmScripts> {
    static WASM: std::sync::OnceLock<Arc<WasmScripts>> = std::sync::OnceLock::new();
    Arc::clone(WASM.get_or_init(|| Arc::new(WasmScripts::default())))
}

/// `rb-script`'s sandbox, made at the first run.
pub struct WasmScripts {
    sandbox: OnceCell<Result<Arc<Sandbox>, String>>,
    running: Semaphore,
}

impl Default for WasmScripts {
    fn default() -> Self {
        Self {
            sandbox: OnceCell::new(),
            running: Semaphore::new(MAX_CONCURRENT),
        }
    }
}

impl WasmScripts {
    async fn sandbox(&self) -> Result<Arc<Sandbox>, String> {
        self.sandbox
            .get_or_init(|| async {
                match tokio::task::spawn_blocking(Sandbox::new).await {
                    Ok(Ok(sandbox)) => Ok(Arc::new(sandbox)),
                    Ok(Err(error)) => {
                        tracing::warn!(%error, "the script engine does not load");
                        Err(format!("{error:#}"))
                    }
                    Err(_) => Err("the script engine's load did not finish".to_owned()),
                }
            })
            .await
            .clone()
    }
}

#[async_trait]
impl ScriptRunner for WasmScripts {
    async fn run(
        &self,
        request: ScriptRequest,
        tools: Arc<dyn ScriptTools>,
    ) -> Result<String, ScriptStop> {
        let arrived = Instant::now();
        let sandbox = self.sandbox().await.map_err(ScriptStop::Engine)?;
        let _permit = self
            .running
            .acquire()
            .await
            .map_err(|_| ScriptStop::Engine("the script sandbox is closed".to_owned()))?;
        // One deadline from arrival: the wait for a turn and the first compile count, as
        // rb-mcp's own timer around this call started then too.
        let timeout = remaining(request.timeout, arrived.elapsed()).ok_or(ScriptStop::Timeout)?;
        let limits = Limits {
            timeout,
            memory_bytes: MEMORY_BYTES,
        };
        sandbox
            .run(
                &request.code,
                &request.args,
                &request.target,
                limits,
                Arc::new(Bridged(tools)),
            )
            .await
            .map_err(stop_of)
    }
}

#[async_trait]
impl SyntaxCheck for WasmScripts {
    /// Parses `code` in the engine, a turn of the runs' taken; an engine that does not load or
    /// a parse that does not end tells nothing - the run says it then.
    async fn check(&self, code: &str) -> Result<(), String> {
        let Ok(sandbox) = self.sandbox().await else {
            return Ok(());
        };
        let Ok(_permit) = self.running.acquire().await else {
            return Ok(());
        };
        let limits = Limits {
            timeout: CHECK_TIMEOUT,
            memory_bytes: MEMORY_BYTES,
        };
        match sandbox.check(code, limits).await {
            Err(RunError::Script(failure)) => Err(syntax_reason(&failure)),
            Ok(()) | Err(_) => Ok(()),
        }
    }
}

/// The engine's failure JSON as one line: `script.syntax: <message> (line <n>)`.
fn syntax_reason(failure: &str) -> String {
    let Ok(body) = serde_json::from_str::<Value>(failure) else {
        return failure.to_owned();
    };
    let code = body["code"].as_str().unwrap_or("script.syntax");
    let message = body["message"].as_str().unwrap_or_default();
    match body["line"].as_u64() {
        Some(line) => format!("{code}: {message} (line {line})"),
        None => format!("{code}: {message}"),
    }
}

/// What is left of `timeout` after `waited`; `None` once nothing is.
fn remaining(timeout: Duration, waited: Duration) -> Option<Duration> {
    timeout.checked_sub(waited).filter(|left| !left.is_zero())
}

/// rb-mcp's bridge as `rb-script`'s tools.
struct Bridged(Arc<dyn ScriptTools>);

#[async_trait]
impl rb_script::Tools for Bridged {
    async fn call(&self, tool: String, arguments: String) -> Result<String, String> {
        self.0.call(&tool, &arguments).await
    }

    async fn call_batch(&self, calls: Vec<(String, String)>) -> Vec<Result<String, String>> {
        self.0.call_batch(calls).await
    }
}

/// The sandbox's stop in rb-mcp's words.
fn stop_of(error: RunError) -> ScriptStop {
    match error {
        RunError::Script(failure) => ScriptStop::Script(failure),
        RunError::Timeout => ScriptStop::Timeout,
        RunError::OutOfMemory => ScriptStop::OutOfMemory,
        RunError::Engine(reason) => ScriptStop::Engine(reason),
    }
}

#[cfg(test)]
#[path = "scripts_tests.rs"]
mod tests;
