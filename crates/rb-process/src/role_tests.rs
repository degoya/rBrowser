use super::*;

/// The command lines of a running instance on Windows (0.9.9-pre.4, 2026-11-27), cut to what
/// matters.
const PROGRAM: &str = r#""C:\Tools\rbrowser\rbrowser.exe""#;

fn line(rest: &str) -> String {
    format!("{PROGRAM} {rest}")
}

// RB-099-32: the processes of the program folder, named by what they are, so the updater and
// the diagnostics can say what holds the folder.
#[test]
fn cef_children_are_named_by_their_type() {
    let image = r"C:\Tools\rbrowser\rbrowser.exe";
    let cases = [
        (
            "--type=renderer --user-data-dir=\"C:\\x y\"",
            ProcessRole::Renderer,
        ),
        (
            "--type=gpu-process --gpu-preferences=UAAAAAAAAADgAAAEAAAAAAAAAAAAAAAAAABgAAEAAAAAAAAAAAAAAAAAAAACAAAAAAAAAAAAAAAAAAAAAAAAAA==",
            ProcessRole::Gpu,
        ),
        (
            "--type=utility --utility-sub-type=network.mojom.NetworkService",
            ProcessRole::Utility,
        ),
        (
            "--type=utility --utility-sub-type=storage.mojom.StorageService",
            ProcessRole::Utility,
        ),
        (
            "--type=crashpad-handler --monitor-self-annotation=ptype=crashpad-handler",
            ProcessRole::Crashpad,
        ),
        ("--type=ppapi-broker", ProcessRole::OtherChild),
    ];
    for (rest, role) in cases {
        assert_eq!(role_of(image, &line(rest)), role, "{rest}");
        assert!(role.is_cef_child(), "{rest}");
    }
}

#[test]
fn the_browser_process_is_rbrowser_without_a_type() {
    let image = r"C:\Tools\rbrowser\rbrowser.exe";
    for rest in [
        "",
        "--project C:\\work\\site",
        "--background --project \"C:\\my site\"",
        "open --project .",
    ] {
        assert_eq!(
            role_of(image, &line(rest)),
            ProcessRole::Browser,
            "{rest:?}"
        );
    }
    assert_eq!(
        role_of(
            "/opt/rbrowser/rbrowser",
            "/opt/rbrowser/rbrowser --project /srv/site"
        ),
        ProcessRole::Browser
    );
    assert!(!ProcessRole::Browser.is_cef_child());
}

#[test]
fn the_mcp_bridge_is_rbrowser_mcp_from_either_program() {
    for image in [
        r"C:\Tools\rbrowser\rbrowser.exe",
        r"C:\Tools\rbrowser\rbrowser.com",
    ] {
        assert_eq!(
            role_of(image, &format!("\"{image}\" mcp")),
            ProcessRole::McpBridge,
            "{image}"
        );
        assert_eq!(
            role_of(image, &format!("{image} --project C:\\p mcp")),
            ProcessRole::McpBridge
        );
    }
    // A project folder called `mcp` is no bridge.
    assert_eq!(
        role_of(r"C:\r\rbrowser.exe", r"C:\r\rbrowser.exe --project mcp"),
        ProcessRole::Browser
    );
    assert!(!ProcessRole::McpBridge.is_cef_child());
}

/// `rbrowser-mcp`, the bridge without CEF (RB-099-40), is the bridge with or without `mcp`.
#[test]
fn the_bridge_without_cef_is_the_mcp_bridge() {
    let copy = r"C:\Users\me\AppData\Local\rBrowser\mcp-bridge\rbrowser-mcp.exe";
    assert_eq!(
        role_of(copy, &format!("\"{copy}\" mcp")),
        ProcessRole::McpBridge
    );
    assert_eq!(role_of(copy, copy), ProcessRole::McpBridge);
    assert_eq!(
        role_of(
            "/opt/rbrowser/rbrowser-mcp",
            "/opt/rbrowser/rbrowser-mcp --project /p"
        ),
        ProcessRole::McpBridge
    );
}

#[test]
fn the_console_twin_the_sidecar_and_the_updater_have_roles_of_their_own() {
    assert_eq!(
        role_of(r"C:\r\rbrowser.com", r"rbrowser.com diagnostics"),
        ProcessRole::ConsoleTwin
    );
    assert_eq!(
        role_of(
            r"C:\r\node\node.exe",
            r#""C:\r\node\node.exe" "C:\r\sidecar\dist\main.js""#
        ),
        ProcessRole::Sidecar
    );
    assert_eq!(
        role_of(
            "/opt/r/node/node",
            "/opt/r/node/node /opt/r/sidecar/dist/main.js"
        ),
        ProcessRole::Sidecar
    );
    assert_eq!(
        role_of(r"C:\r\node\node.exe", r"node.exe C:\other\script.js"),
        ProcessRole::Other
    );
    assert_eq!(
        role_of(
            r"C:\Users\a\AppData\Local\rBrowser\update\updater\rbrowser-updater.exe",
            "rbrowser-updater.exe apply-update --journal j"
        ),
        ProcessRole::Updater
    );
    assert_eq!(
        role_of(r"C:\r\ffmpeg.exe", "ffmpeg.exe -i a"),
        ProcessRole::Other
    );
}

#[test]
fn the_names_of_the_images_are_read_without_case() {
    assert_eq!(
        role_of(
            r"C:\R\RBROWSER.EXE",
            r#""C:\R\RBROWSER.EXE" --type=renderer"#
        ),
        ProcessRole::Renderer
    );
    assert_eq!(
        role_of(r"C:\R\RBrowser.Com", "RBrowser.Com mcp"),
        ProcessRole::McpBridge
    );
}

#[test]
fn a_command_line_splits_as_windows_quotes_it() {
    assert_eq!(
        split_command_line(r#""C:\Program Files\r\rbrowser.exe" --a "b c" d"#),
        [r"C:\Program Files\r\rbrowser.exe", "--a", "b c", "d"]
    );
    assert_eq!(split_command_line("  a   b  "), ["a", "b"]);
    assert_eq!(split_command_line(r#"--x="y z" w"#), ["--x=y z", "w"]);
    assert!(split_command_line("").is_empty());
}

#[test]
fn every_role_has_a_stable_id_and_a_label() {
    let all = [
        ProcessRole::Browser,
        ProcessRole::Renderer,
        ProcessRole::Gpu,
        ProcessRole::Utility,
        ProcessRole::Crashpad,
        ProcessRole::OtherChild,
        ProcessRole::Sidecar,
        ProcessRole::McpBridge,
        ProcessRole::ConsoleTwin,
        ProcessRole::Updater,
        ProcessRole::Other,
    ];
    let ids: std::collections::BTreeSet<&str> = all.iter().map(|role| role.id()).collect();
    assert_eq!(ids.len(), all.len());
    for role in all {
        assert!(
            role.id()
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '-'),
            "{}",
            role.id()
        );
        assert!(!role.label().is_empty());
    }
    assert!(ProcessRole::McpBridge.label().contains("MCP client"));
}
