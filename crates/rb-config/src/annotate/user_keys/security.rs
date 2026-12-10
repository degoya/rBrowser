//! The user settings keys of the Security category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key, protected};

/// The Security category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    protected("mcp.allowEvaluate", Category::Security, "evaluate"),
    // MCP code mode beside evaluate (RB-098-01): a script reaches every tool.
    protected("mcp.scripts.enabled", Category::Security, "evaluate"),
    protected("mcp.scripts.timeoutMs", Category::Security, "evaluate"),
    protected("mcp.scripts.maxCalls", Category::Security, "evaluate"),
    protected("mcp.scripts.maxResultBytes", Category::Security, "evaluate"),
    // RB-110-21: the folder whose files become MCP tools; only a person points it elsewhere.
    protected("mcp.scripts.dir", Category::Security, "evaluate"),
    // The portal (RB-080-05): every key widens what reaches the LAN, so none is MCP's to set.
    protected("portal.enabled", Category::Security, "portal"),
    protected("portal.interface", Category::Security, "portal"),
    protected("portal.port", Category::Security, "portal"),
    protected("portal.pairingTtlSec", Category::Security, "portal"),
    protected("portal.maxDevices", Category::Security, "portal"),
    // RB-090-71: the offer leads to a write of the project config, a person's to allow.
    protected("portal.offerAssetOrigins", Category::Security, "portal"),
    // Logging (RB-010-10, `rb_diag::LogSettings`): a raised level logs MCP payloads, not MCP's.
    key("logs.maxFileSizeMb", Category::Security, "logs"),
    key("logs.maxFiles", Category::Security, "logs"),
    // Sessions (RB-020-07): keeping login cookies on disk is the person's decision, never MCP's.
    protected(
        "sessions.persistSessionCookies",
        Category::Security,
        "sessions",
    ),
    // RB-094-08: what a login state export takes; widening it is the person's decision.
    protected(
        "sessions.stateExportAllDomains",
        Category::Security,
        "sessions",
    ),
    // The presentation over the internet (RB-096-05), after the portal's own keys: each one
    // widens what reaches the internet, so none is MCP's to set.
    protected("portal.presentation.enabled", Category::Security, "portal"),
    protected(
        "portal.presentation.consented",
        Category::Security,
        "portal",
    ),
    protected(
        "portal.presentation.linkTtlSec",
        Category::Security,
        "portal",
    ),
    protected(
        "portal.presentation.maxViewers",
        Category::Security,
        "portal",
    ),
    protected(
        "portal.presentation.allowPaths",
        Category::Security,
        "portal",
    ),
    protected(
        "portal.presentation.denyPaths",
        Category::Security,
        "portal",
    ),
    protected("portal.presentation.pointer", Category::Security, "portal"),
    protected("tools.cloudflaredPath", Category::Security, "portal"),
];
