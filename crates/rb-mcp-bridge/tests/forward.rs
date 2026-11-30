//! `rbrowser-mcp` against an instance in process (RB-099-40): the bridge finds the project
//! upwards from its working folder, reads the instance file under the local folder it was given
//! (the copy's, `<local>/mcp-bridge/..`), and forwards to that instance - the answers come
//! back on stdout as JSON-RPC alone, and the token appears in none of them.

use std::path::Path;
use std::sync::Arc;

use rb_mcp::testing::FakeBackend;
use rb_mcp::{Backend, HttpHandle, McpHttpConfig, McpToken, instance, serve_http};
use rb_mcp_bridge::layout::Located;
use rb_mcp_bridge::project::Surroundings;
use rb_mcp_bridge::run::{bridge, exit};
use serde_json::{Value, json};

async fn start(local: &Path, project: &Path) -> (HttpHandle, McpToken) {
    let token = McpToken::generate().expect("randomness");
    let fake = Arc::new(FakeBackend::default());
    let backend: Arc<dyn Backend> = fake;
    let handle = serve_http(
        backend,
        McpHttpConfig {
            port: 0,
            token: token.clone(),
            // The app's own key for the project: the bridge holds it to the project by its root.
            instance_file: Some(instance::file_path(local, Some("0123456789abcdef"))),
            project: project.display().to_string(),
        },
    )
    .await
    .expect("the server starts");
    (handle, token)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_bridge_forwards_to_the_project_s_instance() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    let project = dir.path().join("site");
    std::fs::create_dir_all(project.join(".rbrowser")).expect("the config folder");
    std::fs::write(project.join(".rbrowser").join("config.json"), "{}").expect("the config");
    let working = project.join("src");
    std::fs::create_dir_all(&working).expect("a sub folder");
    let (server, token) = start(&local, &project).await;

    let input = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": { "name": "rb-mcp-bridge-test", "version": "0" } } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call",
                "params": { "name": "views_list", "arguments": {} } }),
    ]
    .iter()
    .map(Value::to_string)
    .collect::<Vec<_>>()
    .join("\n");
    let located = Located {
        local: local.clone(),
        program: None,
        settings: None,
    };
    let (code, output) = tokio::task::spawn_blocking(move || {
        let mut output = Vec::new();
        let surroundings = Surroundings::new(&working, false, None);
        let code = bridge(None, &surroundings, &located, input.as_bytes(), &mut output);
        (code, output)
    })
    .await
    .expect("the bridge did not panic");
    server.shutdown().await;

    assert_eq!(code, exit::OK);
    let text = String::from_utf8(output).expect("UTF-8");
    assert!(
        !text.contains(token.expose()),
        "the token never reaches stdout"
    );
    let answers: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("only JSON-RPC on stdout"))
        .collect();
    let by_id = |id: u64| {
        answers
            .iter()
            .find(|answer| answer["id"] == id)
            .unwrap_or_else(|| panic!("an answer to {id}: {answers:?}"))
    };
    assert_eq!(by_id(1)["result"]["serverInfo"]["name"], "rbrowser");
    let tools = by_id(2)["result"]["tools"]
        .as_array()
        .expect("the instance's tools");
    assert!(
        tools.iter().any(|tool| tool["name"] == "views_list"),
        "the core tools of the instance: {tools:?}"
    );
    assert!(by_id(3).get("result").is_some(), "{:?}", by_id(3));
}

/// Another project's instance is never the one: the bridge answers offline and ends with 3.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_project_s_instance_is_not_taken() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("local");
    let ours = dir.path().join("ours");
    let theirs = dir.path().join("theirs");
    for project in [&ours, &theirs] {
        std::fs::create_dir_all(project.join(".rbrowser")).expect("the config folder");
        std::fs::write(project.join(".rbrowser").join("config.json"), "{}").expect("the config");
    }
    let (server, _) = start(&local, &theirs).await;
    let input = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
    let located = Located {
        local,
        program: None,
        settings: None,
    };
    let (code, output) = tokio::task::spawn_blocking(move || {
        let mut output = Vec::new();
        let surroundings = Surroundings::new(&ours, false, None);
        let code = bridge(None, &surroundings, &located, input.as_bytes(), &mut output);
        (code, output)
    })
    .await
    .expect("the bridge did not panic");
    server.shutdown().await;
    assert_eq!(code, exit::NO_INSTANCE);
    let answer: Value = serde_json::from_slice(&output).expect("one JSON-RPC answer");
    assert_eq!(answer["error"]["data"]["code"], "mcp.no_instance");
}
