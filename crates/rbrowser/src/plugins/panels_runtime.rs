//! The shared panel runtime (RB-100-47, `docs/adr/0004-shared-panel-runtime.md`): Vue, the Nuxt UI
//! components of the first-party panels, panel-ui and their styles, built once (`npm run
//! build:runtime` in `plugins/web-common/panel-ui`) and part of the app, served to every panel at
//! `rbrowser://plugin/_runtime/<ABI>/`. A panel built against it carries only its own code.
//!
//! The folder lies under the panels' origin, so a panel's `script-src 'self'` and `style-src
//! 'self'` already cover it: the CSP stays as it is. No plugin can shadow it - a plugin id starts
//! with a letter - and the app serves only its own ABI: a panel built for another one refuses to
//! start (its first statement checks `__rbPanelRuntime.abi`).

use super::{Body, PanelFile};

/// The runtime's ABI: `RUNTIME_ABI` of `plugins/web-common/panel-ui/vite.runtime.ts`.
pub const RUNTIME_ABI: u32 = 1;
/// Every runtime file's URL starts with this: `rbrowser://plugin/_runtime/<RUNTIME_ABI>/`.
pub const RUNTIME_ORIGIN: &str = "rbrowser://plugin/_runtime/1/";

/// The runtime's script, a classic one: it sets `globalThis.__rbPanelRuntime`.
const SCRIPT: &[u8] =
    include_bytes!("../../../../plugins/web-common/panel-ui/runtime/dist/panel-runtime.js");
/// The runtime's styles: Tailwind, Nuxt UI and every class the first-party panels name.
const STYLES: &[u8] =
    include_bytes!("../../../../plugins/web-common/panel-ui/runtime/dist/panel-runtime.css");

/// The runtime's files by name, part of the binary: read in place for the process's life.
static FILES: [(&str, PanelFile); 2] = [
    (
        "panel-runtime.js",
        PanelFile {
            body: Body::Static(SCRIPT),
            mime: "text/javascript",
        },
    ),
    (
        "panel-runtime.css",
        PanelFile {
            body: Body::Static(STYLES),
            mime: "text/css",
        },
    ),
];

/// The runtime's file at `path` (a URL without query and fragment), or `None`.
pub fn runtime_file(path: &str) -> Option<&'static PanelFile> {
    let name = path.strip_prefix(RUNTIME_ORIGIN)?;
    FILES
        .iter()
        .find(|(file, _)| *file == name)
        .map(|(_, file)| file)
}

#[cfg(test)]
#[path = "panels_runtime_tests.rs"]
mod tests;
