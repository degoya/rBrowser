//! The `rb.*` signatures in `script_run`'s description, `rb.<name>({ argument, optional? })`:
//! those of the most used core tools ([`super::search::COMMON`]), so a model writes the usual
//! script without asking first, and a pointer to `script_tools` for every other tool of the
//! session - the core's and the loaded plugins' (RB-110-21; before, every tool's signature made
//! the description several kilobytes). Built when the session's server is made ([`describe`]).

use std::borrow::Cow;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::Tool;
use serde_json::Value;

use super::TOOL;
use super::search::{COMMON, SEARCH_TOOL};
use crate::RbMcpServer;

/// One line per tool, by name; `script_run` itself is left out.
#[must_use]
pub fn signatures(tools: &[Tool]) -> String {
    let mut tools: Vec<&Tool> = tools.iter().filter(|tool| tool.name != TOOL).collect();
    tools.sort_by(|a, b| a.name.cmp(&b.name));
    tools
        .iter()
        .map(|tool| signature(tool))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `rb.<name>({ a, b? })`.
pub(crate) fn signature(tool: &Tool) -> String {
    let required: Vec<&str> = tool
        .input_schema
        .get("required")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let arguments: Vec<String> = tool
        .input_schema
        .get("properties")
        .and_then(Value::as_object)
        .map(|properties| {
            properties
                .keys()
                .map(|key| {
                    if required.contains(&key.as_str()) {
                        key.clone()
                    } else {
                        format!("{key}?")
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    if arguments.is_empty() {
        format!("rb.{}({{}})", tool.name)
    } else {
        format!("rb.{}({{ {} }})", tool.name, arguments.join(", "))
    }
}

/// `base` with the signatures of the [`COMMON`] tools of `tools` after it and the pointer to
/// `script_tools`.
#[must_use]
pub fn description(base: &str, tools: &[Tool]) -> String {
    let common: Vec<Tool> = tools
        .iter()
        .filter(|tool| COMMON.contains(&&*tool.name))
        .cloned()
        .collect();
    format!(
        "{base}\n\nInside the script, rb has one async method per tool of this session (the \
         argument is the tool's arguments object; the promise gives the tool's JSON answer; calls \
         started without an await between them run at once, so Promise.all works). The most \
         used:\n{}\nEvery other tool, plugins' included: find its signature with \
         {SEARCH_TOOL}({{ query }}) - as a tool or rb.{SEARCH_TOOL} in the script.",
        signatures(&common)
    )
}

/// Writes the common signatures among the tools `router` serves into its `script_run`
/// description.
pub fn describe(router: &mut ToolRouter<RbMcpServer>) {
    let tools = router.list_all();
    if let Some(route) = router.map.get_mut(TOOL) {
        let base = route.attr.description.as_deref().unwrap_or_default();
        let full = description(base, &tools);
        route.attr.description = Some(Cow::Owned(full));
    }
}

#[cfg(test)]
#[path = "signatures_tests.rs"]
mod tests;
