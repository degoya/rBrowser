//! The user settings keys of the Automation category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key, protected};

/// The Automation category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    protected("cdp.enabled", Category::Automation, "cdp-proxy"),
    protected("cdp.port", Category::Automation, "cdp-proxy"),
    protected("mcp.enabled", Category::Automation, "mcp"),
    // The server's port and wait (RB-030-01); every `mcp.*` key is protected from MCP itself.
    protected("mcp.port", Category::Automation, "mcp"),
    protected("mcp.navigationTimeoutMs", Category::Automation, "mcp"),
    protected("mcp.consoleLogLimit", Category::Automation, "mcp"),
    protected("mcp.networkRequestLimit", Category::Automation, "mcp"),
    protected("mcp.errorLimit", Category::Automation, "mcp"),
    protected("mcp.collectNetwork", Category::Automation, "mcp"),
    protected("mcp.maxAnswerBytes", Category::Automation, "mcp"),
    // `rbrowser mcp` and the audit notice (RB-030-02, RB-030-03).
    protected("mcp.stdioAutoStart", Category::Automation, "mcp"),
    protected("mcp.notifyOnSettingChange", Category::Automation, "mcp"),
    protected("mcp.prompts", Category::Automation, "mcp"),
    protected("mcp.resources", Category::Automation, "mcp"),
    // The AI client the MCP setup shows first (RB-091-09).
    protected("mcp.client", Category::Automation, "mcp"),
    // Flows (RB-040-07): the folder decides which project code runs, so MCP cannot move it.
    protected("automation.flows.dir", Category::Automation, "playwright"),
    key(
        "automation.flows.parallel",
        Category::Automation,
        "playwright",
    ),
    key(
        "automation.flows.timeoutMs",
        Category::Automation,
        "playwright",
    ),
    // RB-090-76: one action's wait, below the flow's.
    key(
        "automation.flows.actionTimeoutMs",
        Category::Automation,
        "playwright",
    ),
    key(
        "automation.flows.syncDuringRun",
        Category::Automation,
        "playwright",
    ),
    key(
        "automation.flows.screenshotOnFailure",
        Category::Automation,
        "playwright",
    ),
    // RB-090-84: what a run does with the views a layout hides, and the layout it may show.
    key(
        "automation.flows.hiddenViews",
        Category::Automation,
        "playwright",
    ),
    key(
        "automation.flows.runLayout",
        Category::Automation,
        "playwright",
    ),
    // RB-090-89: a played recording's hidden view brought into sight.
    key(
        "automation.flows.revealRecording",
        Category::Automation,
        "playwright",
    ),
    // RB-090-91: the Flows panel asks before it deletes a flow.
    key(
        "automation.flows.confirmDelete",
        Category::Automation,
        "playwright",
    ),
    key(
        "wsl.networkingModeOverride",
        Category::Automation,
        "cdp-proxy",
    ),
];
