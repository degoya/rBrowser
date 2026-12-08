use super::*;
use crate::host::ui::recording::UiCall;

/// The switch of [`FILE_CHOOSER_MIN_SIZE_OFF`] as the list holds it.
fn file_chooser() -> (String, Option<String>) {
    (
        "disable-features".to_owned(),
        Some("FileChooserMinWindowSize".to_owned()),
    )
}

#[test]
fn the_pipe_comes_first_and_no_port_is_ever_asked_for() {
    let switches = switches_for(Some("1234,5678"), &NetworkConfig::default(), false);
    assert_eq!(
        switches,
        vec![
            ("remote-debugging-pipe".to_owned(), None),
            (
                "remote-debugging-io-pipes".to_owned(),
                Some("1234,5678".to_owned())
            ),
            (LOGIN_PROMPT_OFF.to_owned(), None),
            file_chooser(),
        ]
    );
    assert!(
        !switches
            .iter()
            .any(|(name, _)| name == "remote-debugging-port")
    );
    assert_eq!(
        switches_for(None, &NetworkConfig::default(), false),
        vec![(LOGIN_PROMPT_OFF.to_owned(), None), file_chooser()]
    );
}

/// RB-099-04: with Chromium's sign-in prompt on, CEF hands a browser's Basic auth challenge to
/// that prompt and never asks `GetAuthCredentials` (`ChromeContentBrowserClientCef::
/// CreateLoginDelegate` at CEF e603d97): no stored credential could ever answer. The switch is
/// on in every launch, whatever the project's network settings.
#[test]
fn every_challenge_reaches_the_apps_handler_not_chromiums_prompt() {
    assert_eq!(LOGIN_PROMPT_OFF, "disable-chrome-login-prompt");
    let network = NetworkConfig {
        host_resolver_rules: Some("MAP shop.test 127.0.0.1".to_owned()),
        ignore_certificate_errors: true,
        proxy: Some("http://proxy:8080".to_owned()),
    };
    for (pipe, network) in [
        (None, NetworkConfig::default()),
        (Some("1,2"), NetworkConfig::default()),
        (None, network),
    ] {
        let switches = switches_for(pipe, &network, false);
        assert_eq!(
            switches
                .iter()
                .filter(|(name, value)| name == LOGIN_PROMPT_OFF && value.is_none())
                .count(),
            1,
            "{switches:?}"
        );
    }
}

#[test]
fn the_project_network_settings_become_switches() {
    let network = NetworkConfig {
        host_resolver_rules: Some("MAP shop.test 127.0.0.1".to_owned()),
        ignore_certificate_errors: true,
        proxy: Some(String::new()),
    };
    let switches = switches_for(None, &network, false);
    assert_eq!(
        switches,
        vec![
            (
                "host-resolver-rules".to_owned(),
                Some("MAP shop.test 127.0.0.1".to_owned())
            ),
            ("ignore-certificate-errors".to_owned(), None),
            (LOGIN_PROMPT_OFF.to_owned(), None),
            file_chooser(),
        ]
    );
}

#[test]
fn a_pac_url_is_not_a_proxy_server() {
    let mut network = NetworkConfig {
        proxy: Some("http://corp/proxy.PAC?v=2".to_owned()),
        ..NetworkConfig::default()
    };
    assert_eq!(switches_for(None, &network, false)[0].0, "proxy-pac-url");
    network.proxy = Some("http://proxy:8080".to_owned());
    assert_eq!(switches_for(None, &network, false)[0].0, "proxy-server");
}

/// RB-100-19: on macOS Chromium keeps the key of its cookie encryption in the login keychain
/// ("Chromium Safe Storage") and asks for the keychain password at the first start - again after
/// every update, since the ad hoc signature changes with each build. The mock keychain keeps the
/// key in the profile, so rBrowser starts without the prompt; other platforms keep their store.
#[test]
fn macos_starts_without_the_keychain_prompt() {
    assert_eq!(MOCK_KEYCHAIN, "use-mock-keychain");
    let mock = |switches: &[(String, Option<String>)]| {
        switches
            .iter()
            .filter(|(name, value)| name == MOCK_KEYCHAIN && value.is_none())
            .count()
    };
    assert_eq!(
        mock(&switches_for(Some("1,2"), &NetworkConfig::default(), true)),
        1
    );
    assert_eq!(
        mock(&switches_for(None, &NetworkConfig::default(), false)),
        0
    );
    assert_eq!(
        browser_switches(None, &NetworkConfig::default()),
        switches_for(None, &NetworkConfig::default(), cfg!(target_os = "macos"))
    );
}

/// RB-100-28: Chromium suppresses a file chooser whose web contents is under 400x300
/// (`FileChooserMinWindowSize`); the app's dialogs open over the 72 px toolbar and views of a
/// phone's width are under 400 px. The feature is off in every launch, on every platform.
#[test]
fn file_choosers_open_over_the_toolbar_and_in_narrow_views() {
    assert_eq!(
        FILE_CHOOSER_MIN_SIZE_OFF,
        ("disable-features", "FileChooserMinWindowSize")
    );
    let network = NetworkConfig {
        host_resolver_rules: Some("MAP shop.test 127.0.0.1".to_owned()),
        ignore_certificate_errors: true,
        proxy: Some("http://proxy:8080".to_owned()),
    };
    for macos in [false, true] {
        for (pipe, network) in [
            (None, NetworkConfig::default()),
            (Some("1,2"), network.clone()),
        ] {
            let switches = switches_for(pipe, &network, macos);
            let features: Vec<_> = switches
                .iter()
                .filter(|(name, _)| name == "disable-features")
                .collect();
            assert_eq!(features, vec![&file_chooser()], "{switches:?}");
        }
    }
}

/// The title bar's two switches (RB-094-19).
fn bar(show_version: bool, show_credit: bool) -> TitleBarSettings {
    TitleBarSettings {
        show_version,
        show_credit,
    }
}

#[test]
fn the_title_names_the_project() {
    let plain = bar(false, false);
    assert_eq!(window_title(None, &plain), "rBrowser");
    assert_eq!(
        window_title(Some(std::path::Path::new("C:\\work\\shop\\")), &plain),
        "shop - rBrowser"
    );
}

// RB-094-19: the version and the credit line, each by its setting, with and without a project.
#[test]
fn the_title_shows_the_version_and_the_credit_by_their_settings() {
    let version = env!("CARGO_PKG_VERSION");
    let credit = "made with ❤ by Alexander Herling / DEGOYA.digital";
    assert_eq!(CREDIT, credit);
    let shop = Some(std::path::Path::new("/home/dev/shop"));
    let cases = [
        (bar(true, true), format!("rBrowser {version} - {credit}")),
        (bar(true, false), format!("rBrowser {version}")),
        (bar(false, true), format!("rBrowser - {credit}")),
        (bar(false, false), "rBrowser".to_owned()),
    ];
    for (settings, product) in cases {
        assert_eq!(window_title(None, &settings), product, "{settings:?}");
        assert_eq!(
            window_title(shop, &settings),
            format!("shop - {product}"),
            "{settings:?}"
        );
    }
    assert_eq!(
        window_title(shop, &TitleBarSettings::default()),
        format!("shop - rBrowser {version} - {credit}"),
        "both are on by default"
    );
}

// RB-094-19: a changed setting reaches the main window at once, with the open project's name.
#[tokio::test]
async fn the_main_window_follows_the_title_bar_settings_at_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path().join("shop");
    std::fs::create_dir_all(&root).expect("mkdir");
    let setup =
        crate::layout::test_support::setup_in(crate::layout::test_support::config(), Some(root));
    let titles = || {
        setup
            .ui
            .calls()
            .into_iter()
            .filter_map(|call| match call {
                UiCall::WindowTitle(title) => Some(title),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let version = env!("CARGO_PKG_VERSION");
    let mut user = setup.core.user_settings();
    user.ui.title_bar.show_credit = false;
    setup.core.replace_user_settings(user);
    assert_eq!(titles().last(), Some(&format!("shop - rBrowser {version}")));
    let mut user = setup.core.user_settings();
    user.ui.title_bar.show_version = false;
    setup.core.replace_user_settings(user);
    assert_eq!(titles().last(), Some(&"shop - rBrowser".to_owned()));
    let mut user = setup.core.user_settings();
    user.ui.title_bar = TitleBarSettings::default();
    setup.core.replace_user_settings(user);
    assert_eq!(
        titles().last(),
        Some(&format!("shop - rBrowser {version} - {CREDIT}"))
    );
}

/// RB-100-33: CEF merges its own `disable-features` list before the app's handler runs
/// (`ChromeMainDelegateCef::BasicStartupComplete`); a switch appended with a value replaces it.
/// On macOS that list holds `AperitifHelpers`, without which every helper launch fails.
#[test]
fn a_feature_list_joins_the_one_on_the_command_line_and_never_replaces_it() {
    assert!(is_feature_list("disable-features"));
    assert!(is_feature_list("enable-features"));
    assert!(!is_feature_list("proxy-server"));
    assert_eq!(
        merge_feature_list("AperitifHelpers,LensOverlay", "FileChooserMinWindowSize"),
        "AperitifHelpers,LensOverlay,FileChooserMinWindowSize"
    );
    assert_eq!(
        merge_feature_list("", "FileChooserMinWindowSize"),
        "FileChooserMinWindowSize"
    );
    assert_eq!(
        merge_feature_list("A,,FileChooserMinWindowSize,", "FileChooserMinWindowSize,B"),
        "A,FileChooserMinWindowSize,B"
    );
}
