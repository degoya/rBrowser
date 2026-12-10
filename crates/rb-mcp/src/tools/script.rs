//! `script_run` (RB-098-01, MCP code mode): a short JavaScript calls the tools itself and only its
//! return value comes back - one call instead of a round trip per tool and view. Off until a
//! person switches on `mcp.scripts.enabled`; the run, its bridge and its answer are
//! [`crate::scripts`]. `script_tools` (RB-110-21) finds the `rb.*` signatures a script needs
//! ([`crate::scripts::search`]).

use std::sync::Arc;
use std::time::{Duration, Instant};

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::Value;

use crate::RbMcpServer;
use crate::answer::{ToolResult, json_result};
use crate::scripts::answer::{Ran, answer, refused};
use crate::scripts::bridge::{Bridge, RouterDispatch};
use crate::scripts::run_log;
use crate::scripts::saved_route::disabled;
use crate::scripts::search::search;
use crate::scripts::{
    MAX_ARGS_BYTES, MAX_CODE_BYTES, ScriptRequest, ScriptStop, ScriptTools, TOOL, codes,
};
use crate::target::TargetArg;

/// How much longer than `mcp.scripts.timeoutMs` the server waits for the sandbox to stop on
/// its own before it gives up on the run.
const STOP_GRACE: Duration = Duration::from_secs(2);

/// `script_run`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScriptRunParams {
    /// The script: the body of an async function with the parameters `args` and `target`;
    /// `return` gives the answer. At most 64 KiB.
    pub code: String,
    /// Any JSON value; the script gets it as `args` (default `{}`).
    #[serde(default)]
    pub args: Option<Value>,
    /// `"all"` (default), a view id or a breakpoint id. The script gets it as `target` and passes
    /// it on to the tools it calls.
    #[serde(default)]
    pub target: Option<TargetArg>,
}

/// `script_tools`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScriptToolsParams {
    /// Words to look for in the tools' names and descriptions (`screenshot`, `cookies copy`).
    #[serde(default)]
    pub query: Option<String>,
    /// Exact tool names whose signatures to answer, before the query's hits.
    #[serde(default)]
    pub names: Option<Vec<String>>,
    /// Also answer the project's saved scripts with their state (offered, disabled, untrusted,
    /// invalid with its reason, conflict with the tool): why a `script_<name>` is missing.
    #[serde(default)]
    pub saved: Option<bool>,
}

#[tool_router(router = script_router, vis = "pub(crate)")]
impl RbMcpServer {
    #[tool(
        description = "Run a short JavaScript that calls rBrowser's tools and answers only what it returns (MCP code mode): one call instead of a round trip per tool and view. code is the body of an async function with args and target; await rb.<tool>(arguments) runs that tool with the guards of a direct call and gives its JSON answer, a refusal throws a ToolError with code and tool; console.log lines come back as logs. Answers result, calls, durationMs (cut at mcp.scripts.maxResultBytes). Sandboxed: no fetch, import, timers, file system or process; at most mcp.scripts.maxCalls calls within mcp.scripts.timeoutMs. Off until a person switches on mcp.scripts.enabled (code script.disabled). Failure codes script.* (syntax, timeout, call_limit, recursion, memory, stack, error) or the tool's own. Example: await rb.navigate({ target, url: args.url }); const v = await rb.evaluate({ target, expression: 'document.documentElement.scrollWidth > innerWidth' }); return v.filter((x) => x.value).map((x) => x.breakpoint);"
    )]
    pub(crate) async fn script_run(
        &self,
        Parameters(params): Parameters<ScriptRunParams>,
        context: RequestContext<RoleServer>,
    ) -> ToolResult {
        Ok(self.run_script(params, context).await)
    }

    #[tool(
        description = "Find rBrowser tools for an MCP code-mode script: answers the rb.* signatures (name, signature, short description, params with their types, optional ones with ?) of the tools whose name or description match the words of query, best first, at most 20 (more: how many did not fit); names gives tools by exact name first. Every tool of this session, plugins' included, except script_run and saved scripts. saved: true also answers the project's saved scripts (.rbrowser/scripts/<name>.js): name, path and state - offered, disabled (code mode off), untrusted (workspace not trusted), invalid (with reason) or conflict (with the tool that has the name) - never a script's description or schema. Also callable in a script as rb.script_tools({ query }). Example: { \"query\": \"cookies\" }"
    )]
    pub(crate) async fn script_tools(
        &self,
        Parameters(params): Parameters<ScriptToolsParams>,
    ) -> ToolResult {
        let query = params.query.unwrap_or_default();
        let names = params.names.unwrap_or_default();
        let saved = params.saved.unwrap_or(false);
        if query.trim().is_empty() && names.is_empty() && !saved {
            return Ok(refused(
                "args.invalid",
                "give query (words to look for), names (exact tool names) or saved: true",
                None,
            ));
        }
        let tools = self.tool_router.list_all();
        let found = search(&tools, &query, &names);
        if !saved {
            return json_result(&found);
        }
        // RB-100-69: the same entries as the shell's list, after the scan a change started;
        // nothing of an untrusted file's head.
        self.backend.saved_scripts_settle().await;
        match self
            .read(|backend| (backend.saved_scripts(), backend.plugin_tools()))
            .await
        {
            Ok((scripts, plugins)) => json_result(&found.with_saved(&scripts, &plugins)),
            Err(failure) => Ok(refused(&failure.code, &failure.message, None)),
        }
    }
}

impl RbMcpServer {
    async fn run_script(
        &self,
        params: ScriptRunParams,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        if !self.backend.options().scripts.enabled {
            return run_log::refused_run(TOOL, disabled());
        }
        if params.code.len() > MAX_CODE_BYTES {
            return run_log::refused_run(
                TOOL,
                refused(
                    "args.invalid",
                    &format!("code is longer than {MAX_CODE_BYTES} bytes"),
                    None,
                ),
            );
        }
        let args = params
            .args
            .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
        let target = params.target.unwrap_or_else(TargetArg::all);
        self.run_code(TOOL, params.code, args, target, context)
            .await
    }

    /// Runs `code` with `args` and `target` in the sandbox, its `rb.*` calls through this
    /// session's router: `script_run`'s run and a saved script's (RB-110-21), `tool` naming
    /// which in the log.
    pub(crate) async fn run_code(
        &self,
        tool: &str,
        code: String,
        args: Value,
        target: TargetArg,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let options = self.backend.options().scripts;
        if !options.enabled {
            return run_log::refused_run(tool, disabled());
        }
        let args = args.to_string();
        if args.len() > MAX_ARGS_BYTES {
            return run_log::refused_run(
                tool,
                refused(
                    "args.invalid",
                    &format!("args is longer than {MAX_ARGS_BYTES} bytes as JSON"),
                    None,
                ),
            );
        }
        let target = serde_json::to_string(&target).unwrap_or_else(|_| "\"all\"".to_owned());
        let Some(runner) = self.backend.script_runner() else {
            return run_log::refused_run(
                tool,
                refused(
                    codes::UNAVAILABLE,
                    "this rBrowser has no script engine",
                    None,
                ),
            );
        };
        let bridge = Arc::new(Bridge::new(
            RouterDispatch::new(self.clone(), context),
            options.max_calls,
        ));
        let tools: Arc<dyn ScriptTools> = bridge.clone();
        let request = ScriptRequest {
            code,
            args,
            target,
            timeout: options.timeout,
        };
        let started = Instant::now();
        let outcome =
            match tokio::time::timeout(options.timeout + STOP_GRACE, runner.run(request, tools))
                .await
            {
                Ok(outcome) => outcome,
                Err(_) => Err(ScriptStop::Timeout),
            };
        let duration = started.elapsed();
        let ran = Ran {
            calls: bridge.calls(),
            duration,
            exceeded: bridge.exceeded(),
        };
        let result = answer(outcome, ran, &options);
        run_log::record(tool, duration, &result, bridge.inner());
        result
    }
}
