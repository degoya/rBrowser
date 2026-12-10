//! The generation of the plugin tools MCP lists (RB-100-39): a value that changes whenever
//! `crate::plugins::mcp::tools` may answer otherwise, so `rb-mcp` computes the tools' revision
//! of a `/mcp` answer again only then (`Backend::plugin_tools_generation`). It is made of what
//! that listing reads: the plugins in effect - their snapshot's generation, one more with each
//! live load, install, update or removal (`crate::analyzer::plugins::generation`) - the window's
//! plugin runtime, and which of its plugins it serves now, workspace trust included. Reading it
//! takes two short locks and no plugin's schema.

use std::hash::{DefaultHasher, Hash, Hasher};

use crate::control::Core;

/// The generation of `core`'s plugin tools now.
pub fn of(core: &Core) -> u64 {
    let generation = crate::analyzer::plugins::generation();
    let served = crate::plugins::for_host(core.host()).map(|runtime| {
        runtime
            .plugins()
            .iter()
            .map(|plugin| (plugin.id.clone(), runtime.serves(&plugin.id)))
            .collect::<Vec<_>>()
    });
    key(generation, served.as_deref())
}

/// The value of the snapshot's `generation` and the runtime's plugins with whether each is
/// served (`None` before the runtime started).
pub(crate) fn key(generation: u64, served: Option<&[(String, bool)]>) -> u64 {
    let mut hasher = DefaultHasher::new();
    generation.hash(&mut hasher);
    served.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
#[path = "plugin_generation_tests.rs"]
mod tests;
