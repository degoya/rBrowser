//! The user settings keys of the General category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key, protected};

/// The General category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    key("ui.language", Category::General, "language"),
    key("ui.theme", Category::General, "appearance"),
    // `project_open` opens one of them: MCP may not add a folder of its choice.
    protected("recentProjects", Category::General, "recent-projects"),
    // Start behaviour (RB-010-11).
    key("startup.openLastProject", Category::General, "startup"),
    key("startup.focusOnOpen", Category::General, "startup"),
    // The setup wizard at the first start and the "Set up project" hint (RB-091-05).
    key("ui.firstRunWizard", Category::General, "startup"),
    // The pages of the last session or the start URL (RB-092-04).
    key("startup.restore", Category::General, "startup"),
    // Self-update (RB-090-02): every key widens what reaches the network or replaces the
    // program, so none is MCP's to set.
    protected("updates.enabled", Category::General, "updates"),
    protected("updates.channel", Category::General, "updates"),
    protected("updates.check", Category::General, "updates"),
    protected("updates.autoInstall", Category::General, "updates"),
    // After the update keys, at the place RB-010-10 gave it.
    key("updates.cefAgeWarning", Category::General, "updates").at(10),
    // The settings window's JSON view in syntax colours (RB-080-42).
    key("settings.jsonHighlight", Category::General, "appearance"),
    // The toolbar in a narrow window (RB-080-52), beside the theme.
    key("ui.toolbar.overflow", Category::General, "appearance"),
    // Code in syntax colours in the panels and the settings' JSON view (RB-080-65), beside the
    // JSON view's own switch.
    key("ui.syntaxHighlight", Category::General, "appearance"),
    // The settings window itself: keys on request (RB-080-70), sections as tabs (RB-080-71).
    key("settings.showKeys", Category::General, "settings-window"),
    key("settings.sectionTabs", Category::General, "settings-window"),
    // Where a link from rBrowser's own surfaces opens (RB-080-92).
    key("ui.openLinksIn", Category::General, "appearance"),
    // How the docked panels start and what their Close does (RB-080-93); the panels' switch in
    // the toolbar (RB-080-79).
    key("ui.toolbar.panelsToggle", Category::General, "appearance"),
    // The portal's button in the toolbar (RB-090-62), beside the toolbar's other switches.
    key("ui.toolbar.portalButton", Category::General, "appearance"),
    // The shell follows Windows' text size (RB-090-26), beside the theme.
    key("ui.followWindowsTextSize", Category::General, "appearance"),
    // The activity bar while something runs (RB-090-67), beside the toolbar's switches.
    key("ui.activityBar.position", Category::General, "appearance"),
    key("ui.activityBar.mode", Category::General, "appearance"),
    key("ui.activityBar.show.video", Category::General, "appearance"),
    key(
        "ui.activityBar.show.recorder",
        Category::General,
        "appearance",
    ),
    key("ui.activityBar.show.flows", Category::General, "appearance"),
    key(
        "ui.activityBar.show.checks",
        Category::General,
        "appearance",
    ),
    key(
        "ui.activityBar.show.portal",
        Category::General,
        "appearance",
    ),
    key(
        "ui.activityBar.show.desync",
        Category::General,
        "appearance",
    ),
    key("ui.activityBar.show.time", Category::General, "appearance"),
    key(
        "ui.activityBar.show.plugins",
        Category::General,
        "appearance",
    ),
    key(
        "ui.activityBar.show.forcedStates",
        Category::General,
        "appearance",
    ),
    // The time zone of the names a person reads (RB-090-69), beside the language.
    key("ui.fileNameTime", Category::General, "language"),
    // The main window's title: the version and the credit line (RB-094-19), beside the theme.
    key("ui.titleBar.showVersion", Category::General, "appearance"),
    key("ui.titleBar.showCredit", Category::General, "appearance"),
];
