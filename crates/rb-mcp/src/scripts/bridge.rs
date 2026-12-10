//! The bridge between a script and the server: every `rb.<tool>(...)` becomes one call through
//! the session's tool router ([`RouterDispatch`]) - the same route, arguments check and guards
//! as the client's own call - after the bridge's checks: no `script_run` and no saved script
//! inside a script (`script.recursion`), at most `mcp.scripts.maxCalls` calls (`script.call_limit`, which then
//! ends the run's answer whatever the script does with it). A name no tool can have
//! (`rb["x".repeat(3e7)]()`) is refused as an unknown tool before anything keeps it, and named
//! in the refusal and the log only cut ([`MAX_TOOL_NAME`]).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Instant, SystemTime};

use async_trait::async_trait;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ErrorCode};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer};
use serde_json::{Map, Value, json};

use super::run_log::InnerCalls;
use super::{ScriptTools, TOOL, codes};
use crate::RbMcpServer;

/// The longest tool name a script can call: MCP's own bound for a tool's name. The longest of
/// rBrowser's is a plugin's, `<mcp_prefix>_<tool>`: 24, 1 and 40 characters.
pub const MAX_TOOL_NAME: usize = 128;

/// How much of a name no tool can have a refusal and the log show.
const SHOWN: usize = 64;

/// Where the bridge sends a call.
#[async_trait]
pub trait Dispatch: Send + Sync + 'static {
    /// The session serves `tool`.
    fn has_tool(&self, tool: &str) -> bool;

    /// Runs the tool `tool` with `arguments`.
    async fn dispatch(
        &self,
        tool: &str,
        arguments: Map<String, Value>,
    ) -> Result<CallToolResponse, ErrorData>;
}

/// The session's own tool router, with the context of the `script_run` request.
pub struct RouterDispatch {
    server: RbMcpServer,
    context: RequestContext<RoleServer>,
}

impl RouterDispatch {
    /// Calls through `server`'s router in `context`.
    #[must_use]
    pub fn new(server: RbMcpServer, context: RequestContext<RoleServer>) -> Self {
        Self { server, context }
    }
}

#[async_trait]
impl Dispatch for RouterDispatch {
    fn has_tool(&self, tool: &str) -> bool {
        self.server.tool_router.has_route(tool)
    }

    async fn dispatch(
        &self,
        tool: &str,
        arguments: Map<String, Value>,
    ) -> Result<CallToolResponse, ErrorData> {
        let params = CallToolRequestParams::new(tool.to_owned()).with_arguments(arguments);
        let call = ToolCallContext::new(&self.server, params, self.context.clone());
        self.server.tool_router.call(call).await
    }
}

/// One run's bridge.
pub struct Bridge<D> {
    dispatch: D,
    max_calls: u32,
    attempts: AtomicU32,
    dispatched: AtomicU32,
    exceeded: AtomicBool,
    inner: InnerCalls,
}

impl<D: Dispatch> Bridge<D> {
    /// A bridge to `dispatch` allowing `max_calls` calls.
    pub fn new(dispatch: D, max_calls: u32) -> Self {
        Self {
            dispatch,
            max_calls,
            attempts: AtomicU32::new(0),
            dispatched: AtomicU32::new(0),
            exceeded: AtomicBool::new(false),
            inner: InnerCalls::default(),
        }
    }

    /// The calls that reached a tool.
    pub fn calls(&self) -> u32 {
        self.dispatched.load(Ordering::Acquire)
    }

    /// The script asked for more calls than allowed.
    pub fn exceeded(&self) -> bool {
        self.exceeded.load(Ordering::Acquire)
    }

    /// Every call the script made, refused ones included, for the run's log entry.
    pub fn inner(&self) -> &InnerCalls {
        &self.inner
    }

    async fn attempt(&self, tool: &str, arguments: &str) -> Result<String, String> {
        if tool == TOOL {
            return Err(refusal(
                codes::RECURSION,
                "script_run cannot be called from a script",
            ));
        }
        if is_saved(tool) {
            return Err(refusal(
                codes::RECURSION,
                "a saved script cannot be called from a script",
            ));
        }
        let attempt = self
            .attempts
            .fetch_add(1, Ordering::AcqRel)
            .saturating_add(1);
        if attempt > self.max_calls || self.exceeded() {
            self.exceeded.store(true, Ordering::Release);
            return Err(refusal(
                codes::CALL_LIMIT,
                &format!(
                    "the script made more than {} tool calls (mcp.scripts.maxCalls)",
                    self.max_calls
                ),
            ));
        }
        let arguments = match serde_json::from_str::<Value>(arguments) {
            Ok(Value::Object(map)) => map,
            Ok(Value::Null) => Map::new(),
            _ => {
                return Err(refusal(
                    "args.invalid",
                    "the arguments of a tool call are one JSON object",
                ));
            }
        };
        if !self.dispatch.has_tool(tool) {
            return Err(refusal(
                "tool.not_found",
                &format!("this rBrowser has no tool {tool}"),
            ));
        }
        self.dispatched.fetch_add(1, Ordering::AcqRel);
        crate::activity::SERVER.record(SystemTime::now());
        tracing::debug!(tool, "script_run: a tool call from the script");
        answer_of(self.dispatch.dispatch(tool, arguments).await)
    }
}

#[async_trait]
impl<D: Dispatch> ScriptTools for Bridge<D> {
    async fn call(&self, tool: &str, arguments: &str) -> Result<String, String> {
        let started = Instant::now();
        if !tool_shaped(tool) {
            let shown = shown(tool);
            let result = Err(refusal(
                "tool.not_found",
                &format!("this rBrowser has no tool {shown}"),
            ));
            self.inner.note(&shown, started.elapsed(), &result);
            return result;
        }
        let result = self.attempt(tool, arguments).await;
        self.inner.note(tool, started.elapsed(), &result);
        result
    }
}

/// Whether `tool` has the form of a tool's name, core or plugin: `[a-z0-9_]`, 1 to
/// [`MAX_TOOL_NAME`] characters.
fn tool_shaped(tool: &str) -> bool {
    (1..=MAX_TOOL_NAME).contains(&tool.len())
        && tool
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// A name no tool can have as a refusal and the log show it: its start, escaped to one line.
fn shown(tool: &str) -> String {
    rb_util::text::cut_ellipsis(tool, SHOWN)
        .escape_debug()
        .to_string()
}

/// Whether `tool` has the form of a saved script's tool (RB-110-21) and is no core tool
/// (`script_tools` is one): a script calls no saved script, as it calls no `script_run`.
fn is_saved(tool: &str) -> bool {
    super::saved::name_of_tool(tool).is_some() && !super::saved_route::is_core(tool)
}

/// A refusal as the engine reads it: `{code, message, legacyCode?}` - the flat code a dotted one
/// replaced, until 1.0 ([`crate::codes`]), so a script's `error.legacyCode` still finds it.
#[must_use]
pub fn refusal(code: &str, message: &str) -> String {
    let mut body = Map::new();
    body.insert("code".to_owned(), json!(code));
    body.insert("message".to_owned(), json!(message));
    crate::codes::add_legacy(&mut body);
    Value::Object(body).to_string()
}

/// A tool's response as the script gets it: the JSON of its text (one block: the value, several:
/// an array; an image as its type and size, never its bytes); an error as a refusal.
fn answer_of(response: Result<CallToolResponse, ErrorData>) -> Result<String, String> {
    match response {
        Ok(CallToolResponse::Complete(result)) => content_of(&result),
        Ok(_) => Err(refusal(
            "script.unsupported_answer",
            "the tool asked the client for input, which a script cannot give",
        )),
        Err(error) => {
            let code = error
                .data
                .as_ref()
                .and_then(|data| data.get("code"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| code_of(error.code).to_owned());
            Err(refusal(&code, &error.message))
        }
    }
}

/// The stable code of a JSON-RPC error the router answered.
fn code_of(code: ErrorCode) -> &'static str {
    if code.0 == ErrorCode::METHOD_NOT_FOUND.0 {
        "tool.not_found"
    } else if code.0 == ErrorCode::INVALID_PARAMS.0 {
        "args.invalid"
    } else {
        "tool.failed"
    }
}

fn content_of(result: &CallToolResult) -> Result<String, String> {
    let wire = serde_json::to_value(result).unwrap_or(Value::Null);
    let values: Vec<Value> = wire["content"]
        .as_array()
        .map(|blocks| blocks.iter().map(block_value).collect())
        .unwrap_or_default();
    if wire["isError"].as_bool().unwrap_or(false) {
        let first = values.first().cloned().unwrap_or(Value::Null);
        let code = first["code"].as_str().unwrap_or("tool.failed");
        let message = first["error"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| first.to_string());
        return Err(refusal(code, &message));
    }
    let value = match <[Value; 1]>::try_from(values) {
        Ok([one]) => one,
        Err(values) => Value::Array(values),
    };
    Ok(value.to_string())
}

fn block_value(block: &Value) -> Value {
    match block["type"].as_str() {
        Some("text") => {
            let text = block["text"].as_str().unwrap_or_default();
            serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()))
        }
        Some("image") => json!({
            "type": "image",
            "mimeType": block["mimeType"],
            "bytes": block["data"].as_str().map_or(0, |data| data.len() / 4 * 3),
        }),
        other => json!({ "type": other }),
    }
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;
