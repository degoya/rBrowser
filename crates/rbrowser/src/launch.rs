//! What a launch decides before CEF starts: the browser's own switches and the window title.
//! The main window's title follows `ui.titleBar` (RB-094-19) at once
//! ([`on_user_settings_changed`]); the other windows keep their own titles.

use rb_config::{NetworkConfig, TitleBarSettings};

use crate::control::Core;

/// The credit line at the end of the main window's title (RB-094-19): the owner's, fixed text,
/// never translated.
pub const CREDIT: &str = "made with ❤ by Alexander Herling / DEGOYA.digital";

/// Chromium's own sign-in prompt off, so every Basic auth challenge reaches the app's
/// `GetAuthCredentials` (`cef_app/auth.rs`): with the prompt on, CEF hands a browser's challenge
/// to the prompt and never asks the handler, so no stored credential could answer (RB-099-04).
pub const LOGIN_PROMPT_OFF: &str = "disable-chrome-login-prompt";

/// Chromium's mock keychain on macOS (RB-100-19): the key that encrypts cookies and saved logins
/// in the profile stays in the profile instead of the login keychain ("Chromium Safe Storage"),
/// so no keychain password prompt meets the person at the start - with the ad hoc signed build
/// it came again after every update. Basic auth credentials keep the real keychain
/// (`basic_auth/store_macos.rs`).
pub const MOCK_KEYCHAIN: &str = "use-mock-keychain";

/// Chromium's minimum size for a file chooser off (RB-100-28): with `FileChooserMinWindowSize`
/// on, a chooser whose web contents is under 400x300 is suppressed - every dialog of the app,
/// which opens over the 72 px toolbar (`cef_app/dialogs.rs`), and every `<input type=file>` in a
/// view of a phone's width. The owner gave up the guard against choosers of tiny pop-up windows
/// for that (2026-12-07). The only `disable-features` switch of the list: the handler joins it
/// with CEF's own ([`merge_feature_list`]), a second entry here would replace the first.
pub const FILE_CHOOSER_MIN_SIZE_OFF: (&str, &str) =
    ("disable-features", "FileChooserMinWindowSize");

/// The switches the browser process adds to its command line: the CDP pipe (ADR 0001,
/// Decision 4; no port), the project's network settings, which apply to this instance only,
/// [`LOGIN_PROMPT_OFF`], [`FILE_CHOOSER_MIN_SIZE_OFF`] and, on macOS, [`MOCK_KEYCHAIN`].
pub fn browser_switches(
    pipe: Option<&str>,
    network: &NetworkConfig,
) -> Vec<(String, Option<String>)> {
    switches_for(pipe, network, cfg!(target_os = "macos"))
}

/// [`browser_switches`] for the platform given, so every platform's list is tested anywhere.
fn switches_for(
    pipe: Option<&str>,
    network: &NetworkConfig,
    macos: bool,
) -> Vec<(String, Option<String>)> {
    let mut switches = Vec::new();
    if let Some(pipe) = pipe {
        switches.push(("remote-debugging-pipe".to_owned(), None));
        switches.push((
            "remote-debugging-io-pipes".to_owned(),
            Some(pipe.to_owned()),
        ));
    }
    if let Some(rules) = network
        .host_resolver_rules
        .as_ref()
        .filter(|rules| !rules.is_empty())
    {
        switches.push(("host-resolver-rules".to_owned(), Some(rules.clone())));
    }
    if let Some(proxy) = network.proxy.as_ref().filter(|proxy| !proxy.is_empty()) {
        // A PAC script is given as its URL; anything else is the proxy server itself.
        let path = proxy.split(['?', '#']).next().unwrap_or_default();
        let name = if path.to_ascii_lowercase().ends_with(".pac") {
            "proxy-pac-url"
        } else {
            "proxy-server"
        };
        switches.push((name.to_owned(), Some(proxy.clone())));
    }
    if network.ignore_certificate_errors {
        switches.push(("ignore-certificate-errors".to_owned(), None));
    }
    switches.push((LOGIN_PROMPT_OFF.to_owned(), None));
    let (features, file_chooser) = FILE_CHOOSER_MIN_SIZE_OFF;
    switches.push((features.to_owned(), Some(file_chooser.to_owned())));
    if macos {
        switches.push((MOCK_KEYCHAIN.to_owned(), None));
    }
    switches
}

/// Whether `name` is one of Chromium's feature list switches, whose value
/// [`merge_feature_list`] joins with the one already on the command line (RB-100-33).
pub fn is_feature_list(name: &str) -> bool {
    matches!(name, "disable-features" | "enable-features")
}

/// A feature list switch's value: the entries already there first, then `ours`, each once, empty
/// ones dropped. CEF puts its own `disable-features` on the command line before the app's handler
/// runs (on macOS `AperitifHelpers`, without which no helper process starts), and appending the
/// switch again replaces the value (RB-100-33).
pub fn merge_feature_list(existing: &str, ours: &str) -> String {
    let mut names: Vec<&str> = Vec::new();
    for name in existing.split(',').chain(ours.split(',')).map(str::trim) {
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(",")
}

/// The main window's title: the project's folder name, then the product, its version
/// (`ui.titleBar.showVersion`, as About shows it) and the credit line
/// (`ui.titleBar.showCredit`): `shop - rBrowser 0.9.4 - made with ❤ by ...`.
pub fn window_title(project: Option<&std::path::Path>, bar: &TitleBarSettings) -> String {
    let name = project.and_then(|root| {
        let written = root.to_string_lossy().replace('/', "\\");
        written
            .trim_end_matches('\\')
            .rsplit('\\')
            .next()
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
    });
    let mut title = name.map_or_else(String::new, |name| format!("{name} - "));
    title.push_str("rBrowser");
    if bar.show_version {
        title.push(' ');
        title.push_str(env!("CARGO_PKG_VERSION"));
    }
    if bar.show_credit {
        title.push_str(" - ");
        title.push_str(CREDIT);
    }
    title
}

/// The user settings changed: the main window takes its title again, `ui.titleBar` may have.
pub fn on_user_settings_changed(core: &Core) {
    let project = core.host().project_root();
    let title = window_title(project.as_deref(), &core.user_settings().ui.title_bar);
    core.ui().set_window_title(title);
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;
