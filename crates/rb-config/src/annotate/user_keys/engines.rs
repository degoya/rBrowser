//! The user settings keys of the Engines category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key, protected};

/// The Engines category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    // Switching the sandbox off weakens every view: never over MCP (RB-010-04).
    protected("engines.chromium.sandbox", Category::Engines, "chromium").at(10),
    // Chrome extensions (RB-080-06): a folder is code in every view - only the person names
    // one, never MCP; nor may MCP switch the extensions or the Web Store on or off (security
    // review RB-090-06, finding 2; RB-090-21). The project's offers are not protected: they
    // only offer, under workspace trust.
    protected(
        "engines.chromium.extensions.enabled",
        Category::Engines,
        "chromium",
    ),
    protected(
        "engines.chromium.extensions.unpacked",
        Category::Engines,
        "chromium",
    ),
    key(
        "engines.chromium.extensions.offerProjectRecommendations",
        Category::Engines,
        "chromium",
    ),
    // Web Store installs (RB-080-23): every install asks the person in the window (MCP) or is
    // their command; the switch itself is the person's (RB-090-21).
    protected(
        "engines.chromium.extensions.allowWebStore",
        Category::Engines,
        "chromium",
    ),
    key(
        "engines.chromium.extensions.checkUpdatesAtStart",
        Category::Engines,
        "chromium",
    ),
    // Firefox over WebDriver BiDi (RB-040-02): the program, the profile folder and the extra
    // prefs decide what runs and where it writes - never over MCP.
    protected("engines.firefox.path", Category::Engines, "firefox"),
    protected("engines.firefox.profileDir", Category::Engines, "firefox"),
    key("engines.firefox.syncSource", Category::Engines, "firefox"),
    protected("engines.firefox.extraPrefs", Category::Engines, "firefox"),
    protected("engines.nodePath", Category::Engines, "node"),
    // The Node sidecar (RB-040-03); the browsers folder decides where downloads land.
    key("engines.nodeRpcTimeoutMs", Category::Engines, "node"),
    protected(
        "engines.playwrightBrowsersPath",
        Category::Engines,
        "webkit",
    ),
    // WebKit through Playwright (RB-040-04).
    key("engines.webkit.enabled", Category::Engines, "webkit"),
    key("engines.webkit.syncSource", Category::Engines, "webkit"),
    // The external windows of Firefox and WebKit (RB-040-01).
    key("engines.external.placement", Category::Engines, "external"),
    key(
        "engines.external.restartOnCrash",
        Category::Engines,
        "external",
    ),
    key("engines.external.showTiles", Category::Engines, "external"),
    // A Firefox or WebKit view in its grid cell (RB-080-39).
    key("engines.external.embed", Category::Engines, "external"),
    // The page of a view in its cell scaled to the cell (RB-080-40).
    key(
        "engines.external.scaleToCell",
        Category::Engines,
        "external",
    ),
    // The browser Lighthouse runs in (RB-080-58): it names a program, never over MCP.
    protected("engines.lighthouseBrowserPath", Category::Engines, "node"),
    // Safari over safaridriver on macOS (RB-095-03); its section follows WebKit's.
    key("engines.safari.enabled", Category::Engines, "safari"),
    key(
        "engines.safari.technologyPreview",
        Category::Engines,
        "safari",
    ),
    // Chrome on an Android device over ADB (RB-095-02): what may run on the machine.
    protected("engines.android.enabled", Category::Engines, "android"),
    protected("engines.android.adbPath", Category::Engines, "android"),
    // The device reaches this machine's loopback port (RB-096-12): it widens what reaches a
    // local server, so only the person sets it.
    protected(
        "engines.android.reverseLocalhost",
        Category::Engines,
        "android",
    ),
    // iOS over safaridriver on macOS (RB-095-04): Simulator or device, after Safari's section.
    key("engines.ios.mode", Category::Engines, "ios"),
    key("engines.ios.defaultSimulator", Category::Engines, "ios"),
    key("engines.ios.bootTimeoutSec", Category::Engines, "ios"),
    // A person's own CEF runtime (RB-100-11): a folder whose DLLs run inside rBrowser - the
    // person's word alone, never MCP's; in Chromium's section after the extensions.
    protected("engines.chromium.ownRuntime", Category::Engines, "chromium"),
];
