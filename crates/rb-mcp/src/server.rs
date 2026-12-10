//! The MCP server: one [`RbMcpServer`] per session over a shared [`Backend`]. The tools live in
//! `tools/<area>.rs`, each a thin layer over a command of the one registry or a read of the host;
//! the prompts in [`crate::prompts`], the read-only resources in [`crate::resources`]
//! (RB-095-01).

use std::sync::{Arc, Mutex};

use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    handler::server::router::tool::ToolRouter,
    model::{
        CallToolRequestParams, CallToolResponse, GetPromptRequestParams, GetPromptResponse,
        Implementation, ListPromptsResult, ListResourceTemplatesResult, ListResourcesResult,
        PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse,
        ServerCapabilities, ServerConfig, Tool,
    },
    service::RequestContext,
    tool_handler,
};
use serde_json::Value;

use crate::answer::rpc_error;
use crate::backend::{Backend, ToolFailure};
use crate::tools::plugins::PluginToolInfo;

/// What the server tells an agent at the start, kept beside the code; `server_tests` holds the
/// tools it names against [`RbMcpServer::tool_names`].
pub const INSTRUCTIONS: &str = include_str!("instructions.md");

/// One MCP session's server.
#[derive(Clone)]
pub struct RbMcpServer {
    pub(crate) backend: Arc<dyn Backend>,
    pub(crate) tool_router: ToolRouter<Self>,
}

impl RbMcpServer {
    /// A server over `backend` with every tool.
    #[must_use]
    pub fn new(backend: Arc<dyn Backend>) -> Self {
        let (plugins, saved) = listed(backend.as_ref());
        let tool_router = Self::router_with(plugins, saved);
        Self {
            backend,
            tool_router,
        }
    }

    /// The core tools, the loaded plugins' `tools` (RB-060-12) and the offered saved scripts
    /// `saved` (RB-110-21); `script_run` lists the `rb.*` signatures of every tool this session
    /// serves (RB-098-01).
    fn router_with(tools: Vec<PluginToolInfo>, saved: Vec<Tool>) -> ToolRouter<Self> {
        let mut tool_router = Self::router()
            + crate::tools::plugins::router(tools)
            + crate::scripts::saved_route::router(saved);
        crate::scripts::signatures::describe(&mut tool_router);
        tool_router
    }

    /// Every core tool this server offers, annotated ([`crate::annotations`]).
    pub(crate) fn router() -> ToolRouter<Self> {
        let mut router = Self::views_router()
            + Self::views_edit_router()
            + Self::project_router()
            + Self::layout_router()
            + Self::app_router()
            + Self::page_router()
            + Self::logs_router()
            + Self::config_router()
            + Self::sync_router()
            + Self::capture_router()
            + Self::checks_export_router()
            + Self::bug_report_router()
            + Self::cdp_router()
            + Self::flows_router()
            + Self::engines_router()
            + Self::cookies_router()
            + Self::recorder_router()
            + Self::pseudo_locale_router()
            + Self::time_control_router()
            + Self::recorder_steps_router()
            + Self::visual_router()
            + Self::sitemap_router()
            + Self::env_compare_router()
            + Self::compare_engines_router()
            + Self::metrics_router()
            + Self::video_router()
            + Self::status_router()
            + Self::extensions_router()
            + Self::network_debug_router()
            + Self::portal_router()
            + Self::portal_present_router()
            + Self::devtools_router()
            + Self::bookmarks_router()
            + Self::panels_router()
            + Self::plugin_catalogue_router()
            + Self::page_zoom_router()
            + Self::force_state_router()
            + Self::updates_router()
            + Self::restore_last_router()
            + Self::android_router()
            + Self::ios_router()
            + Self::script_router();
        // RB-099-16: every core tool says what it does to its world.
        crate::annotations::annotate(&mut router);
        router
    }

    /// The names of every tool, sorted: what the coverage test holds the commands against.
    #[must_use]
    pub fn tool_names() -> Vec<String> {
        let mut names: Vec<String> = Self::router()
            .list_all()
            .into_iter()
            .map(|tool| tool.name.into_owned())
            .collect();
        names.sort();
        names
    }

    /// Runs the command `id` of the registry off the async workers.
    pub(crate) async fn command(&self, id: &str, args: Value) -> Result<Value, ToolFailure> {
        let backend = Arc::clone(&self.backend);
        let id = id.to_owned();
        tokio::task::spawn_blocking(move || backend.run_command(&id, args))
            .await
            .map_err(|_| ToolFailure::new("mcp.internal", "the command did not finish"))?
            .map_err(ToolFailure::from)
    }

    /// Runs `read` on the backend off the async workers.
    pub(crate) async fn read<T: Send + 'static>(
        &self,
        read: impl FnOnce(&dyn Backend) -> T + Send + 'static,
    ) -> Result<T, ToolFailure> {
        let backend = Arc::clone(&self.backend);
        tokio::task::spawn_blocking(move || read(backend.as_ref()))
            .await
            .map_err(|_| ToolFailure::new("mcp.internal", "the read did not finish"))
    }
}

/// The plugin tools of `backend` and the tools of its offered saved scripts (RB-110-21).
fn listed(backend: &dyn Backend) -> (Vec<PluginToolInfo>, Vec<Tool>) {
    let plugins = backend.plugin_tools();
    let saved = crate::scripts::saved_route::offered_tools(&backend.saved_scripts(), &plugins);
    (plugins, saved)
}

/// What the servers over one backend share (RB-100-39): the stateless HTTP transport makes a
/// server for every `/mcp` request, and every answer names the tools' revision
/// (`http::TOOLS_REVISION`). Both come from one read of the plugin tools, kept while
/// [`Backend::plugin_tools_generation`] and [`Backend::saved_scripts_generation`] stay; a backend
/// without a plugin generation is read for each.
pub(crate) struct ToolCache {
    backend: Arc<dyn Backend>,
    kept: Mutex<Option<Built>>,
}

/// The router and the revision of one generation of the plugin tools and the saved scripts.
struct Built {
    generation: (u64, Option<u64>),
    router: ToolRouter<RbMcpServer>,
    revision: String,
}

impl ToolCache {
    pub(crate) fn new(backend: Arc<dyn Backend>) -> Self {
        Self {
            backend,
            kept: Mutex::new(None),
        }
    }

    /// A server for one request, with the router of the plugin tools now.
    pub(crate) fn server(&self) -> RbMcpServer {
        let tool_router = self
            .with_built(|built| built.router.clone())
            .unwrap_or_else(|| {
                let (plugins, saved) = listed(self.backend.as_ref());
                RbMcpServer::router_with(plugins, saved)
            });
        RbMcpServer {
            backend: Arc::clone(&self.backend),
            tool_router,
        }
    }

    /// The revision of the plugin tools now.
    pub(crate) fn revision(&self) -> String {
        self.with_built(|built| built.revision.clone())
            .unwrap_or_else(|| crate::http::tools_revision(self.backend.as_ref()))
    }

    /// `read` of the build of the current generation, built when there is none yet; `None` for
    /// a backend without a generation. The generation is read before the tools, so a change
    /// while they are read leaves the next call to build again.
    fn with_built<T>(&self, read: impl FnOnce(&Built) -> T) -> Option<T> {
        let generation = (
            self.backend.plugin_tools_generation()?,
            self.backend.saved_scripts_generation(),
        );
        let mut kept = rb_util::lock(&self.kept);
        if let Some(built) = kept.as_ref()
            && built.generation == generation
        {
            return Some(read(built));
        }
        let (tools, saved) = listed(self.backend.as_ref());
        let revision = crate::http::revision_of(&tools, &saved);
        let built = kept.insert(Built {
            generation,
            router: RbMcpServer::router_with(tools, saved),
            revision,
        });
        Some(read(&*built))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for RbMcpServer {
    /// The router's call; a saved script's tool the session does not list answers why - code
    /// mode off, the workspace untrusted (RB-110-21) - instead of "no such tool".
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if !self.tool_router.has_route(&request.name)
            && let Some(refusal) = self.saved_refusal(&request.name).await
        {
            return Ok(refusal.into());
        }
        let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        self.tool_router.call(call).await
    }

    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                // Sent by `rbrowser mcp` when plugin tools come or go (`http::TOOLS_REVISION`).
                .enable_tool_list_changed()
                // RB-095-01: always declared, as `mcp.prompts` and `mcp.resources` change at
                // runtime; switched off, the lists are empty and a get or read is refused.
                .enable_prompts()
                .enable_resources()
                .build(),
        )
        .with_instructions(INSTRUCTIONS);
        let mut implementation = Implementation::default();
        implementation.name = "rbrowser".to_owned();
        implementation.title = Some("rBrowser".to_owned());
        implementation.version = env!("CARGO_PKG_VERSION").to_owned();
        info.server_info = implementation;
        info
    }

    async fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, ErrorData> {
        Ok(ListPromptsResult::with_all_items(self.prompt_list()))
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, ErrorData> {
        self.prompt_get(&request.name, request.arguments.as_ref())
            .map(Into::into)
            .map_err(|failure| rpc_error(&failure))
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(self.resource_list()))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        Ok(ListResourceTemplatesResult::with_all_items(
            self.resource_templates(),
        ))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        self.resource_read(&request.uri)
            .await
            .map(Into::into)
            .map_err(|failure| rpc_error(&failure))
    }
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
