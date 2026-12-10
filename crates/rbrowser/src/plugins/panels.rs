//! The plugins' panels (RB-060-12): which panels the shell offers, their files under
//! `rbrowser://plugin/<id>/<path>`, and the requests of the panels window (`pluginPanel`).
//!
//! A panel runs in an `<iframe sandbox="allow-scripts">` of the panels window: an opaque origin,
//! no `cefQuery` (only a shell page's main frame has it), no top navigation, popups or forms. Its
//! files carry a CSP without network ([`PANEL_CSP`]) - as a header with `sandbox allow-scripts`,
//! and as the document's first element - and the shell's own CSP lets the frame navigate to
//! nothing but `rbrowser://plugin`. It talks to its plugin only through the shell's bridge
//! (`ui/src/panels/bridge.ts`), which this module answers. Vue, Nuxt UI and panel-ui come once
//! for every first-party panel, from the shared runtime under the same origin (RB-100-47,
//! [`runtime`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use rb_plugin_host::{LoadedEntry, PanelPlacement, PluginManifest};
use rb_plugin_types::PluginKind;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[path = "panels_runtime.rs"]
pub mod runtime;
use runtime::runtime_file;

/// The host of the panels' files under the app's scheme.
pub const PANEL_HOST: &str = "plugin";
/// Every panel file's URL starts with this.
pub const PANEL_ORIGIN: &str = "rbrowser://plugin/";
/// What a panel document may load: its plugin's files and inline code, no network at all.
pub const PANEL_CSP: &str = "default-src 'none'; script-src 'self' 'unsafe-inline'; \
     style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; \
     media-src 'self' data:; connect-src 'none'; frame-src 'none'; worker-src 'none'; \
     form-action 'none'; base-uri 'none'";
/// The header form of [`PANEL_CSP`]: the document is sandboxed even when loaded on its own.
pub const PANEL_CSP_HEADER: &str = "default-src 'none'; script-src 'self' 'unsafe-inline'; \
     style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; \
     media-src 'self' data:; connect-src 'none'; frame-src 'none'; worker-src 'none'; \
     form-action 'none'; base-uri 'none'; sandbox allow-scripts";
/// The response headers of every panel file (RB-100-17): the sandboxing CSP, and DNS
/// prefetching off - the CSP does not govern it, so a `<a href>` to a made-up host would leak
/// its name to the resolver otherwise.
pub const PANEL_HEADERS: [(&str, &str); 2] = [
    ("Content-Security-Policy", PANEL_CSP_HEADER),
    ("X-DNS-Prefetch-Control", "off"),
];
/// The globals a panel frame loses when its script context is made (RB-100-17): `connect-src`
/// does not govern WebRTC, whose ICE candidates (STUN, TURN) reach any host. A panel has no use
/// for a peer connection; without the constructors it cannot make one.
pub const WEBRTC_GLOBALS: [&str; 3] = [
    "RTCPeerConnection",
    "webkitRTCPeerConnection",
    "RTCIceTransport",
];

/// Whether a navigation to `target` of a frame in a shell page's browser is refused
/// (RB-100-17): a panel's frame - `chain`, its URL and then each ancestor's, holds a panel's
/// document - goes only to a panel's file. Otherwise a panel could swap its document for a
/// `data:` or `blob:` one whose URL no longer says it is a panel, and that one would keep
/// WebRTC ([`in_panel`]).
pub fn panel_navigation_refused<'a>(
    chain: impl IntoIterator<Item = &'a str>,
    target: &str,
) -> bool {
    in_panel(chain) && !in_panel([target])
}

/// Whether a script context belongs to a panel: `urls` are its frame's URL, then each
/// ancestor's. A frame below a panel counts too - an `about:blank` child shares the panel's
/// origin and would hand it a fresh realm with every constructor.
pub fn in_panel<'a>(urls: impl IntoIterator<Item = &'a str>) -> bool {
    urls.into_iter().any(|url| {
        url.get(..PANEL_ORIGIN.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(PANEL_ORIGIN))
    })
}

/// One panel the shell offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelInfo {
    pub plugin: String,
    pub panel: String,
    /// The title in the plugin's locales (the key when it has none).
    pub title: String,
    pub placement: PanelPlacement,
    /// The manifest's Lucide icon name for the side bar (RB-080-61), checked by the plugin
    /// host; absent when the manifest names none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// `rbrowser://plugin/<id>/<entry>`.
    pub url: String,
}

/// The URL of plugin `plugin`'s package member `path`.
#[must_use]
pub fn file_url(plugin: &str, path: &str) -> String {
    format!("{PANEL_ORIGIN}{plugin}/{path}")
}

/// The panels of the feature plugins of `manifests` but those `hidden`
/// (`plugins.panelsHidden`), with their titles from `texts`.
pub fn panels_of<'a>(
    manifests: impl IntoIterator<Item = &'a PluginManifest>,
    hidden: &BTreeSet<String>,
    texts: impl Fn(&str) -> String,
) -> Vec<PanelInfo> {
    manifests
        .into_iter()
        .filter(|manifest| manifest.is(PluginKind::Feature) && !hidden.contains(&manifest.id))
        .flat_map(|manifest| {
            manifest.panels.iter().map(|panel| PanelInfo {
                plugin: manifest.id.clone(),
                panel: panel.id.clone(),
                title: texts(&panel.title),
                placement: panel.placement,
                icon: panel.icon.clone(),
                url: file_url(&manifest.id, &panel.entry),
            })
        })
        .collect()
}

/// `html` with the CSP meta element in front of everything, so the parser puts it first in the
/// head and it holds before any of the plugin's elements; DNS prefetching off beside it
/// (RB-100-17: once off, a later element cannot switch it on again).
#[must_use]
pub fn with_csp(html: &[u8]) -> Vec<u8> {
    let mut document = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"{PANEL_CSP}\">\n\
         <meta http-equiv=\"x-dns-prefetch-control\" content=\"off\">\n"
    )
    .into_bytes();
    document.extend_from_slice(html);
    document
}

/// One file a panel loads.
#[derive(Clone, Debug)]
pub struct PanelFile {
    body: Body,
    pub mime: &'static str,
}

/// Where a panel file's bytes are: its own (an HTML file with the CSP put first), the plugin's
/// loaded files, shared and not copied (RB-090-38), or the app's own (the shared runtime).
#[derive(Clone, Debug)]
enum Body {
    Own(Vec<u8>),
    Static(&'static [u8]),
    Shared {
        files: Arc<BTreeMap<String, Vec<u8>>>,
        path: String,
    },
}

impl PanelFile {
    /// A file of `bytes` of its own.
    #[must_use]
    pub fn owned(bytes: Vec<u8>, mime: &'static str) -> Self {
        Self {
            body: Body::Own(bytes),
            mime,
        }
    }

    /// The file with bytes of its own: a copy of a shared one, so keeping it keeps only it.
    #[must_use]
    pub fn detached(self) -> Self {
        match self.body {
            Body::Own(_) | Body::Static(_) => self,
            Body::Shared { .. } => Self::owned(self.bytes().to_vec(), self.mime),
        }
    }

    /// The file's bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        match &self.body {
            Body::Own(bytes) => bytes,
            Body::Static(bytes) => bytes,
            Body::Shared { files, path } => files.get(path).map(Vec::as_slice).unwrap_or_default(),
        }
    }
}

impl PartialEq for PanelFile {
    fn eq(&self, other: &Self) -> bool {
        self.mime == other.mime && self.bytes() == other.bytes()
    }
}

impl Eq for PanelFile {}

/// Every panel file of the feature plugins among `plugins` (each manifest with its `page/` and
/// `panel/` members), by URL; an HTML file with its CSP, any other one the plugin's own bytes.
pub fn panel_files<'a>(
    plugins: impl IntoIterator<Item = (&'a PluginManifest, &'a Arc<BTreeMap<String, Vec<u8>>>)>,
) -> BTreeMap<String, PanelFile> {
    let mut files = BTreeMap::new();
    for (manifest, ui_files) in plugins {
        if !manifest.is(PluginKind::Feature) || manifest.panels.is_empty() {
            continue;
        }
        for (path, bytes) in ui_files.iter() {
            if !path.starts_with("panel/") {
                continue;
            }
            let mime = crate::shell::mime_type(std::path::Path::new(path));
            let body = if mime == "text/html" {
                Body::Own(with_csp(bytes))
            } else {
                Body::Shared {
                    files: Arc::clone(ui_files),
                    path: path.clone(),
                }
            };
            files.insert(file_url(&manifest.id, path), PanelFile { body, mime });
        }
    }
    files
}

/// Each loaded plugin's manifest with its `page/` and `panel/` members.
pub fn with_files(
    loaded: &[LoadedEntry],
) -> impl Iterator<Item = (&PluginManifest, &Arc<BTreeMap<String, Vec<u8>>>)> {
    loaded
        .iter()
        .map(|entry| (entry.plugin.manifest(), &entry.ui_files))
}

/// The panel files of the plugins in effect, by URL, and the plugins' generation they were built
/// for: built again after a live change (RB-092-06). Each file lives as long as the process, so
/// the browser may read it in place ([`kept_or_leaked`]).
type Files = (u64, BTreeMap<String, &'static PanelFile>);
static FILES: Mutex<Option<Files>> = Mutex::new(None);

/// The file at `url` (query and fragment ignored), for the scheme handler; `None` for anything
/// else.
pub fn resource(url: &str) -> Option<&'static PanelFile> {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    if !path.starts_with(PANEL_ORIGIN) {
        return None;
    }
    // The shared runtime is the app's, not a plugin's: served while the plugins load too.
    if let Some(file) = runtime_file(path) {
        return Some(file);
    }
    // The generation first: a swap after it builds once more, never a stale set for good.
    let generation = crate::analyzer::plugins::generation();
    // Never built empty while the first choice holds the load (RB-091-08).
    let loaded = crate::analyzer::plugins::unless_held()?;
    let mut files = rb_util::lock(&FILES);
    if files.as_ref().is_none_or(|(built, _)| *built != generation) {
        let previous = files.take().map(|(_, by_url)| by_url).unwrap_or_default();
        let fresh = panel_files(with_files(&loaded.report.loaded));
        *files = Some((generation, kept_or_leaked(fresh, &previous)));
    }
    files
        .as_ref()
        .and_then(|(_, by_url)| by_url.get(path).copied())
}

/// `fresh` with every file `previous` holds alike at the same URL taken from it, and each other
/// one leaked for the process: CEF reads a file in place, also after a live change replaced the
/// plugin (RB-092-06). Only a new or changed file costs memory; a URL left out is not served. The
/// first set (`previous` empty) shares its plugins' files - the memory they hold anyway; after a
/// live change a new or changed file is leaked as a copy of its own, so it never keeps a whole
/// version of its plugin's files.
pub fn kept_or_leaked(
    fresh: BTreeMap<String, PanelFile>,
    previous: &BTreeMap<String, &'static PanelFile>,
) -> BTreeMap<String, &'static PanelFile> {
    fresh
        .into_iter()
        .map(|(url, file)| {
            let kept = previous.get(&url).copied().filter(|old| **old == file);
            let file = kept.unwrap_or_else(|| {
                let file = if previous.is_empty() {
                    file
                } else {
                    file.detached()
                };
                &*Box::leak(Box::new(file))
            });
            (url, file)
        })
        .collect()
}

/// A request of the panels window.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PanelRequest {
    /// The panels offered: `{"panels": [PanelInfo]}`.
    List,
    /// A command or a tool of `plugin`, for one of its panels: `{"value": <answer>}`.
    Call {
        plugin: String,
        #[serde(default)]
        command: Option<String>,
        #[serde(default)]
        tool: Option<String>,
        #[serde(default)]
        args: Value,
    },
    /// The plugin's texts and settings: `{"strings": {...}, "settings": {...}}`.
    Settings { plugin: String },
    /// The installed plugins, for Settings > Plugins (RB-080-51): `{"loading", "plugins":
    /// [PluginRow], "folders"}` ([`super::list`]). A read: it installs and trusts nothing.
    Installed,
    /// The page shows panel `panel` of plugin `plugin` now, so the panels dock, undock or move
    /// with it (RB-080-57): `{"value": null}`. It opens and runs nothing.
    Selected { plugin: String, panel: String },
    /// The page shows the core's panel `panel` now (`findings`, RB-080-69); as `selected`.
    SelectedCore { panel: String },
    /// The plugin catalogue for Settings > Plugins > Catalog (RB-091-01), its repositories
    /// fetched again first with `refresh`: `{repositories, refused, entries, updates, installs,
    /// installed}` ([`super::catalog::answer`]).
    Catalog {
        #[serde(default)]
        refresh: bool,
    },
    /// Downloads and reviews what `repository` offers as `id` at `version` (RB-091-01): `{"value":
    /// {"review": {capabilities, grants, key}}}`, the full grants and the publisher key's state
    /// the dialog shows. It installs and trusts nothing. The settings window only.
    CatalogPrepare {
        repository: String,
        id: String,
        version: String,
    },
    /// Installs what `repository` offers as `id` at `version`, with the grants and the key the
    /// person confirmed (RB-091-01): `{"value": {id, version, restart}}`. Only the settings
    /// window's main frame reaches it (`settings_window::guard`); no MCP tool sends it.
    CatalogInstall {
        repository: String,
        id: String,
        version: String,
        consent: super::catalog::ConsentRequest,
    },
    /// Removes a plugin the catalogue installed (RB-091-01): `{"value": {id, restart}}`.
    CatalogRemove { id: String },
    /// The first-party plugins the first-run wizard offers (RB-091-04, RB-091-05): `{"value":
    /// {offline, plugins: [{id, name, description, category, sizeBytes, recommended, origin,
    /// grants, installed, version}]}}` ([`super::bundle_offer::available`]). The settings window
    /// only.
    Available,
    /// Installs the chosen first-party plugins, each from the repository first and the bundle
    /// otherwise (RB-091-04): `{"value": {results: [{id, ok, error?, origin}], restart}}`, with a
    /// `pluginInstallProgress` message before and after each. The settings window only.
    InstallChosen { ids: Vec<String> },
    /// Takes the named plugins out of the choice and removes the catalogue's copies (RB-091-04):
    /// `{"value": {results: [{id, ok, error?}], restart}}`. The settings window only.
    RemoveChosen { ids: Vec<String> },
    /// The first-run wizard's Skip (review 7): the recommended set is chosen and the choice no
    /// longer waits for the wizard: `{"value": {chosen, restart}}`. The settings window only.
    ApplyRecommended,
}

/// What a call names, checked: exactly one of a command and a tool, arguments within `limit`
/// bytes of JSON (`plugins.panelMessageMaxBytes`, RB-090-44).
///
/// # Errors
///
/// The reason as text; over the limit the failure's code and parameters, naming the setting.
pub fn checked_call(
    command: Option<String>,
    tool: Option<String>,
    args: &Value,
    limit: usize,
) -> Result<Call, String> {
    if args.to_string().len() > limit {
        return Err(super::commands::failure_text(
            &super::panel_limit::too_large(limit),
        ));
    }
    match (command, tool) {
        (Some(command), None) => Ok(Call::Command(command)),
        (None, Some(tool)) => Ok(Call::Tool(tool)),
        _ => Err("a call names exactly one of `command` and `tool`".to_owned()),
    }
}

/// A checked call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Command(String),
    Tool(String),
}

/// The panel event of plugin `plugin` (`event` of [`super::runtime::PanelSink`]) as the
/// `pluginPanel` event's message.
#[must_use]
pub fn event_message(plugin: &str, event: Value) -> Value {
    let mut event = event;
    if let Value::Object(fields) = &mut event {
        fields.insert("plugin".to_owned(), Value::String(plugin.to_owned()));
    }
    json!({ "event": event })
}

/// A panel's settings, `settings` (the plugin's own keys), with the app's theme as `ui.theme`
/// (`system`, `light`, `dark`), so a panel follows the app and not only the system (RB-080-62).
#[must_use]
pub fn with_theme(settings: Value, theme: rb_config::Theme) -> Value {
    let mut fields = match settings {
        Value::Object(fields) => fields,
        _ => serde_json::Map::new(),
    };
    fields.insert(
        "ui.theme".to_owned(),
        serde_json::to_value(theme).unwrap_or(Value::Null),
    );
    Value::Object(fields)
}

#[cfg(test)]
#[path = "panels_tests.rs"]
mod tests;
