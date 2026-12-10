//! The saved scripts' tools in the session (RB-110-21): the offered ones as routes beside the
//! core and plugin tools ([`offered_tools`], [`router`]); a call reads the script again through
//! the app ([`crate::Backend::saved_script`] - file, head and trust as they are now) and runs it
//! as `script_run` runs a script. A tool of that form that is not listed - code mode off, the
//! workspace untrusted - answers why ([`RbMcpServer::saved_refusal`]) instead of "no such tool".

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;

use rmcp::handler::server::router::tool::{ToolRoute, ToolRouter};
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{CallToolResponse, CallToolResult, Tool};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer};
use serde_json::{Map, Value};

use super::answer::refused;
use super::run_log;
use super::saved::{self, SavedScripts};
use super::{ENABLED_KEY, codes};
use crate::RbMcpServer;
use crate::target::TargetArg;
use crate::tools::plugins::PluginToolInfo;

/// Whether `tool` is a core tool.
#[must_use]
pub fn is_core(tool: &str) -> bool {
    static CORE: OnceLock<BTreeSet<String>> = OnceLock::new();
    CORE.get_or_init(|| RbMcpServer::tool_names().into_iter().collect())
        .contains(tool)
}

/// The tools of the saved scripts `saved` offers beside the plugin tools `plugins`: a name a
/// core or plugin tool has is left out, with a warning in the log.
#[must_use]
pub fn offered_tools(saved: &SavedScripts, plugins: &[PluginToolInfo]) -> Vec<Tool> {
    let taken = |name: &str| is_core(name) || plugins.iter().any(|tool| tool.name == name);
    for entry in &saved.entries {
        if let saved::Status::Conflict(tool) = saved.status(entry, taken) {
            tracing::warn!(
                file = entry.path.as_str(),
                tool = tool.as_str(),
                "a saved script shadows a tool; not offered"
            );
        }
    }
    saved
        .offered(taken)
        .into_iter()
        .map(|(entry, head)| saved::tool(entry, head))
        .collect()
}

/// The routes of the saved tools `tools`.
pub(crate) fn router(tools: Vec<Tool>) -> ToolRouter<RbMcpServer> {
    let mut router = ToolRouter::new();
    for tool in tools {
        router.add_route(ToolRoute::new_dyn(tool, call));
    }
    router
}

type Answer<'a> = Pin<Box<dyn Future<Output = Result<CallToolResponse, ErrorData>> + Send + 'a>>;

fn call(context: ToolCallContext<'_, RbMcpServer>) -> Answer<'_> {
    Box::pin(async move {
        let ToolCallContext {
            request_context,
            service,
            name,
            arguments,
            ..
        } = context;
        let args = arguments.unwrap_or_default();
        Ok(service.run_saved(&name, args, request_context).await.into())
    })
}

/// The refusal of a run while code mode is off.
pub(crate) fn disabled() -> CallToolResult {
    refused(
        codes::DISABLED,
        "MCP code mode is switched off; a person can switch it on in rBrowser at \
         Settings > Security & Privacy > Evaluate (rbrowser://settings/mcp.scripts.enabled)",
        Some(ENABLED_KEY),
    )
}

/// The refusal of a saved script in a workspace nobody trusted.
fn untrusted() -> CallToolResult {
    refused(
        saved::UNTRUSTED,
        "the saved scripts of this project run only after a person trusted its workspace in \
         rBrowser; no tool can trust it",
        None,
    )
}

impl RbMcpServer {
    /// Runs the saved script of the tool `tool` with the tool's arguments: `target` taken out
    /// as the script's `target`, the rest its `args`. A refusal before the run is a run of the
    /// activity record too ([`run_log::refused_run`]).
    pub(crate) async fn run_saved(
        &self,
        tool: &str,
        args: Map<String, Value>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        match self.saved_call(tool, args).await {
            Ok((code, args, target)) => {
                self.run_code(tool, code, Value::Object(args), target, context)
                    .await
            }
            Err(refusal) => run_log::refused_run(tool, *refusal),
        }
    }

    /// The code, the arguments and the target of a run of the saved script of `tool`, or why
    /// it cannot run (boxed: an answer is large beside the code).
    async fn saved_call(
        &self,
        tool: &str,
        mut args: Map<String, Value>,
    ) -> Result<(String, Map<String, Value>, TargetArg), Box<CallToolResult>> {
        if !self.backend.options().scripts.enabled {
            return Err(Box::new(disabled()));
        }
        let Some(name) = saved::name_of_tool(tool) else {
            return Err(Box::new(refused(
                "tool.not_found",
                &format!("no saved script {tool}"),
                None,
            )));
        };
        let script = self.backend.saved_script(name).await.map_err(|failure| {
            Box::new(refused(
                &failure.code,
                &failure.message,
                failure.settings_key.as_deref(),
            ))
        })?;
        let target = match args.remove("target") {
            None | Some(Value::Null) => TargetArg::all(),
            Some(value) => serde_json::from_value::<TargetArg>(value).map_err(|_| {
                Box::new(refused(
                    "args.invalid",
                    "target is \"all\", a view id or a breakpoint id",
                    None,
                ))
            })?,
        };
        if let Err(reason) = saved::check_args(&script.head.params, &args) {
            return Err(Box::new(refused("args.invalid", &reason, None)));
        }
        Ok((script.code, args, target))
    }

    /// Why the tool `tool`, which the session does not list, cannot run: code mode off
    /// (`script.disabled`) or the workspace untrusted (`scripts.untrusted`) while the project
    /// has a saved script of that name, recorded as a refused run; `None` otherwise (the router
    /// answers it is unknown).
    pub(crate) async fn saved_refusal(&self, tool: &str) -> Option<CallToolResult> {
        let name = saved::name_of_tool(tool)?.to_owned();
        let saved = self.read(|backend| backend.saved_scripts()).await.ok()?;
        saved.entries.iter().find(|entry| entry.name == name)?;
        let refusal = if !self.backend.options().scripts.enabled {
            disabled()
        } else if !saved.trusted {
            untrusted()
        } else {
            return None;
        };
        Some(run_log::refused_run(tool, refusal))
    }
}

#[cfg(test)]
#[path = "saved_route_tests.rs"]
mod tests;
