//! The user settings keys of the Plugins category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key, protected};

/// The Plugins category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    // Plugins (RB-010-03, `docs/plugins.md`): installing, enabling, trusting, widening protected.
    protected("plugins.disabled", Category::Plugins, "installed"),
    protected("plugins.trustedKeys", Category::Plugins, "installed"),
    protected("plugins.developmentMode", Category::Plugins, "installed"),
    key("plugins.crashLimit", Category::Plugins, "installed"),
    key("plugins.compileCache", Category::Plugins, "installed"),
    // The plugin runtime (RB-060-12): a page script runs in every page, so switching one back on
    // is the person's; hiding a panel is not.
    protected(
        "plugins.pageScriptsDisabled",
        Category::Plugins,
        "installed",
    ),
    key("plugins.panelsHidden", Category::Plugins, "installed"),
    // Lighthouse beyond the views' sites reads local and LAN pages (RB-090-21): the person's.
    protected("plugins.lighthouseAnyUrl", Category::Plugins, "installed"),
    // The consent probe beyond public addresses reads local and LAN pages (RB-094-09).
    protected("plugins.consentProbeAnyUrl", Category::Plugins, "installed"),
    // The plugin panels' message limit (RB-090-44); `plugins.*` is refused to MCP as a root.
    key(
        "plugins.panelMessageMaxBytes",
        Category::Plugins,
        "installed",
    ),
    // The bundled plugins in the list of Settings > Plugins (RB-080-51).
    key("plugins.showBundled", Category::Plugins, "installed"),
    // The plugin panels floating or docked in the window (RB-080-57), beside their list.
    key("panels.dock", Category::Plugins, "installed"),
    key("panels.dockSize.left", Category::Plugins, "installed"),
    key("panels.dockSize.right", Category::Plugins, "installed"),
    key("panels.dockSize.bottom", Category::Plugins, "installed"),
    // The docked panels open, at the icon rail or hidden (RB-080-93, `panels.dockCollapsed` of
    // RB-080-61 before) and the panels' side bar (RB-080-61), beside the dock keys.
    key("panels.dockState", Category::Plugins, "installed"),
    key("panels.sidebar", Category::Plugins, "installed"),
    // How the docked panels start and what their Close does (RB-080-93); the panels' switch in
    // the toolbar (RB-080-79).
    key("panels.dockAtStart", Category::Plugins, "installed"),
    key("panels.closeTo", Category::Plugins, "installed"),
    key("panels.keepFrames", Category::Plugins, "installed"),
    // The plugin catalogue (RB-091-01): a repository decides what may be installed and the start
    // check reaches the network, so neither is MCP's to set.
    protected("plugins.catalog.repositories", Category::Plugins, "catalog"),
    protected("plugins.catalog.checkOnStart", Category::Plugins, "catalog"),
    // The bundled first-party plugins (RB-091-04): an update installed by itself and the
    // repository as the source decide what runs, so neither is MCP's to set.
    protected("plugins.catalog.autoUpdate", Category::Plugins, "catalog"),
    protected(
        "plugins.catalog.preferRepository",
        Category::Plugins,
        "catalog",
    ),
    key(
        "plugins.catalog.missingNotice",
        Category::Plugins,
        "catalog",
    ),
    key("plugins.catalog.newNotice", Category::Plugins, "catalog"),
];
