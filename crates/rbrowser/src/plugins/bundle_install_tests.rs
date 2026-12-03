use rb_ipc::PluginGrantDetails;

use super::{
    INVALID_CODE, grants_within, live_after, note_installed, progress_message, refuse_mcp,
    valid_ids, with_session,
};

fn grants() -> PluginGrantDetails {
    PluginGrantDetails {
        cdp_domains: vec!["DOM".to_owned(), "CSS".to_owned()],
        project_globs: vec!["src/**".to_owned()],
        http_rate_per_second: Some(5),
        risky: vec!["cdp:DOM".to_owned()],
        ..PluginGrantDetails::default()
    }
}

/// RD-1260-02: the repository's version installs without a review only when it asks for
/// nothing the bundled one does not.
#[test]
fn the_same_or_fewer_grants_are_within_more_are_not() {
    let shipped = grants();
    assert!(grants_within(&shipped, &shipped));
    let fewer = PluginGrantDetails {
        cdp_domains: vec!["CSS".to_owned()],
        http_rate_per_second: Some(2),
        ..PluginGrantDetails::default()
    };
    assert!(grants_within(&fewer, &shipped));
    for wider in [
        PluginGrantDetails {
            evaluate: true,
            ..grants()
        },
        PluginGrantDetails {
            cdp_domains: vec!["Network".to_owned()],
            ..grants()
        },
        PluginGrantDetails {
            http_rate_per_second: Some(9),
            ..grants()
        },
        PluginGrantDetails {
            window_image: true,
            ..grants()
        },
        PluginGrantDetails {
            write_globs: vec!["**".to_owned()],
            ..grants()
        },
        PluginGrantDetails {
            sidecar_methods: vec!["lighthouse.run".to_owned()],
            ..grants()
        },
        // RB-090-06 (S2): an update that adds page scripts is not installed by itself.
        PluginGrantDetails {
            page_scripts: vec!["document-idle".to_owned()],
            ..grants()
        },
    ] {
        assert!(!grants_within(&wider, &shipped), "{wider:?}");
    }
    let no_http = PluginGrantDetails {
        http_rate_per_second: None,
        ..grants()
    };
    assert!(!grants_within(&shipped, &no_http), "http on top");
}

/// RB-090-06 (S2): page scripts at a new `run_at` - `document-start`, before the page's own
/// scripts - ask for more than the ones shipped; the same ones do not.
#[test]
fn page_scripts_are_within_only_at_the_shipped_run_ats() {
    let shipped = PluginGrantDetails {
        page_scripts: vec!["document-idle".to_owned()],
        ..grants()
    };
    assert!(grants_within(&shipped, &shipped));
    assert!(grants_within(&grants(), &shipped), "fewer");
    let earlier = PluginGrantDetails {
        page_scripts: vec!["document-idle".to_owned(), "document-start".to_owned()],
        ..grants()
    };
    assert!(!grants_within(&earlier, &shipped));
}

/// The wizard's request: between 1 and 256 plugin ids, each once, in its order.
#[test]
fn the_ids_are_checked_and_deduplicated() {
    let ids =
        valid_ids(vec!["seo".to_owned(), "todo".to_owned(), "seo".to_owned()]).expect("valid");
    assert_eq!(ids, ["seo", "todo"]);
    assert_eq!(valid_ids(Vec::new()).expect_err("empty").1, INVALID_CODE);
    assert_eq!(
        valid_ids(vec!["Not An Id".to_owned()]).expect_err("bad").1,
        INVALID_CODE
    );
    assert!(
        valid_ids(vec!["seo".to_owned(); 300]).is_ok(),
        "the same id 300 times is one"
    );
    let many: Vec<String> = (0..257).map(|index| format!("p{index}")).collect();
    assert!(valid_ids(many).is_err());
}

#[test]
fn a_progress_event_is_a_plugin_panel_message() {
    let message = progress_message("seo", 1, 3, "failed", Some("plugins.bundle.error.offline"));
    assert_eq!(
        message,
        serde_json::json!({ "pluginInstallProgress": {
            "id": "seo", "done": 1, "total": 3, "state": "failed",
            "error": "plugins.bundle.error.offline"
        } })
    );
    let message = progress_message("seo", 0, 3, "installing", None);
    assert!(message["pluginInstallProgress"].get("error").is_none());
}

/// Review 6: what this session installed is the base of the next update check.
#[test]
fn a_session_install_raises_the_base_of_the_next_check() {
    let shipped = rb_plugin_host::Shipped {
        id: "session-raise".to_owned(),
        version: "1.0.0".parse().expect("version"),
        fingerprint: "f".repeat(64),
        capabilities: Default::default(),
    };
    assert_eq!(with_session(shipped.clone()).version.to_string(), "1.0.0");
    note_installed("session-raise", "1.1.0");
    assert_eq!(with_session(shipped).version.to_string(), "1.1.0");
}

#[test]
fn a_change_loads_live_once_and_never_on_top_of_a_held_load() {
    // RB-092-06: a load the first choice held starts with the answer; only without it the
    // plugins load again, and only a load that ran says "live" (no restart notice).
    let mut reloads = 0;
    assert!(live_after(true, || {
        reloads += 1;
        true
    }));
    assert_eq!(reloads, 0, "the held load comes with the answer");
    assert!(live_after(false, || {
        reloads += 1;
        true
    }));
    assert!(!live_after(false, || {
        reloads += 1;
        false
    }));
    assert_eq!(reloads, 2);
}

/// RB-094-13 review: MCP never installs a plugin, whatever tool would forward the command.
#[test]
fn mcp_never_runs_plugins_install() {
    assert!(refuse_mcp("plugins.install").is_err());
    assert!(refuse_mcp("plugins.list").is_ok());
}
