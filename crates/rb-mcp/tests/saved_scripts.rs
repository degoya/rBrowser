//! Saved scripts as MCP tools end to end over Streamable HTTP (RB-110-21), with the JSON-program
//! sandbox of `rb_mcp::testing`: a trusted workspace with code mode on lists
//! `script_overflow_check` with its schema and runs it with the tool's arguments; untrusted or
//! with code mode off it is not listed and a direct call says why; a change of the scripts is a
//! new tools revision (what `rbrowser mcp` turns into `notifications/tools/list_changed`); inside
//! a saved script every guard and limit of `script_run` holds.

use std::sync::Arc;
use std::time::Duration;

use rb_mcp::scripts::saved::{Head, SavedEntry, SavedScripts};
use rb_mcp::testing::{FakeBackend, FakeScripts};
use rb_mcp::{Backend, HttpHandle, McpHttpConfig, McpOptions, McpToken, ScriptOptions, serve_http};
use serde_json::{Value, json};

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .http_status_as_error(false)
        .build()
        .new_agent()
}

/// The answer's JSON and its tools revision.
fn post(url: &str, bearer: &str, body: &Value) -> (Value, String) {
    let mut response = agent()
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .header("Authorization", bearer)
        .content_type("application/json")
        .send(body.to_string())
        .expect("an answer");
    let revision = response
        .headers()
        .get(rb_mcp::http::TOOLS_REVISION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let text = response.body_mut().read_to_string().unwrap_or_default();
    (serde_json::from_str(&text).unwrap_or(Value::Null), revision)
}

fn call(id: u32, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

struct Running {
    handle: HttpHandle,
    url: String,
    bearer: String,
    fake: Arc<FakeBackend>,
    runner: Arc<FakeScripts>,
}

impl Running {
    async fn post(&self, body: Value) -> (Value, String) {
        let (url, bearer) = (self.url.clone(), self.bearer.clone());
        tokio::task::spawn_blocking(move || post(&url, &bearer, &body))
            .await
            .expect("the request ran")
    }

    /// The tool `name` called with `arguments`: is-error and the answer's JSON.
    async fn tool(&self, name: &str, arguments: Value) -> (bool, Value) {
        let (answer, _) = self
            .post(call(
                7,
                "tools/call",
                json!({ "name": name, "arguments": arguments }),
            ))
            .await;
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().unwrap_or("null");
        (
            result["isError"].as_bool().unwrap_or(false),
            serde_json::from_str(text).unwrap_or(Value::Null),
        )
    }

    /// The listed tools and the revision.
    async fn list(&self) -> (Vec<Value>, String) {
        let (answer, revision) = self.post(call(9, "tools/list", json!({}))).await;
        let tools = answer["result"]["tools"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        (tools, revision)
    }
}

async fn start() -> Running {
    let token = McpToken::generate().expect("randomness");
    let fake = Arc::new(FakeBackend::default());
    let runner = Arc::new(FakeScripts::default());
    fake.set_script_runner(runner.clone());
    let backend: Arc<dyn Backend> = fake.clone();
    let handle = serve_http(
        backend,
        McpHttpConfig {
            port: 0,
            token: token.clone(),
            instance_file: None,
            project: "/home/me/site".to_owned(),
        },
    )
    .await
    .expect("the server starts");
    let running = Running {
        url: handle.mcp_url(),
        bearer: format!("Bearer {}", token.expose()),
        handle,
        fake,
        runner,
    };
    running
        .post(call(
            1,
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": { "name": "rb-mcp-test", "version": "0" } }),
        ))
        .await;
    running
}

fn options(fake: &FakeBackend, scripts: ScriptOptions) {
    fake.set_options(McpOptions {
        navigation_timeout: Duration::from_millis(500),
        scripts,
        ..McpOptions::default()
    });
}

fn on() -> ScriptOptions {
    ScriptOptions {
        enabled: true,
        ..ScriptOptions::default()
    }
}

fn overflow_check(trusted: bool) -> SavedScripts {
    SavedScripts {
        enabled: true,
        trusted,
        entries: vec![
            SavedEntry {
                name: "overflow_check".to_owned(),
                path: ".rbrowser/scripts/overflow_check.js".to_owned(),
                head: Ok(Head {
                    description: "Navigates every view to url and answers the views with \
                                  horizontal overflow."
                        .to_owned(),
                    params: json!({ "type": "object",
                                    "properties": { "url": { "type": "string" } },
                                    "required": ["url"] }),
                    read_only: false,
                }),
            },
            SavedEntry {
                name: "navigate".to_owned(),
                path: ".rbrowser/scripts/navigate.js".to_owned(),
                head: Ok(Head {
                    description: "Shadows a core tool.".to_owned(),
                    params: json!({ "type": "object" }),
                    read_only: true,
                }),
            },
            SavedEntry {
                name: "broken".to_owned(),
                path: ".rbrowser/scripts/broken.js".to_owned(),
                head: Err("script.syntax: unexpected token at line 3".to_owned()),
            },
        ],
    }
}

/// The overflow check as the fake's JSON program: navigate and evaluate every view.
const OVERFLOW_PROGRAM: &str = r#"{ "calls": [
    ["navigate", { "target": "all", "url": "https://shop.test/" }],
    ["evaluate", { "target": "all",
                   "expression": "document.documentElement.scrollWidth > innerWidth" }]
], "return": "answers" }"#;

fn names(tools: &[Value]) -> Vec<&str> {
    tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_saved_script_is_a_tool_only_with_trust_and_code_mode_and_runs_as_script_run() {
    let running = start().await;
    let fake = &running.fake;
    options(fake, on());
    let (_, empty) = running.list().await;

    fake.saved().set(
        overflow_check(true),
        &[("overflow_check", OVERFLOW_PROGRAM)],
    );
    let (tools, revision) = running.list().await;
    assert_ne!(revision, empty, "a new revision: the client lists again");
    let listed = names(&tools);
    assert!(listed.contains(&"script_overflow_check"), "{listed:?}");
    assert!(!listed.contains(&"script_navigate"), "shadows navigate");
    assert!(!listed.contains(&"script_broken"), "does not parse");
    let tool = tools
        .iter()
        .find(|tool| tool["name"] == "script_overflow_check")
        .expect("listed");
    assert_eq!(tool["inputSchema"]["required"], json!(["url"]));
    assert!(tool["inputSchema"]["properties"]["target"].is_object());

    // The run: navigate and evaluate every view, the tool's arguments as args.
    fake.set_options(McpOptions {
        allow_evaluate: true,
        navigation_timeout: Duration::from_millis(500),
        scripts: on(),
        ..McpOptions::default()
    });
    fake.answer_cdp(
        "Runtime.evaluate",
        json!({ "result": { "type": "boolean", "value": true } }),
    );
    let (error, overflow) = running
        .tool(
            "script_overflow_check",
            json!({ "url": "https://shop.test/", "target": "mobile" }),
        )
        .await;
    assert!(!error, "{overflow}");
    assert_eq!(overflow["calls"], 2);
    assert_eq!(fake.url_of(1).as_deref(), Some("https://shop.test/"));
    let run = running.runner.runs().pop().expect("a run");
    assert_eq!(
        serde_json::from_str::<Value>(&run.args).ok(),
        Some(json!({ "url": "https://shop.test/" }))
    );
    assert_eq!(run.target, "\"mobile\"");

    let (error, missing) = running.tool("script_overflow_check", json!({})).await;
    assert!(error);
    assert_eq!(missing["code"], "args.invalid");

    // Untrusted: not listed, and a direct call says why.
    fake.saved().set(
        overflow_check(false),
        &[("overflow_check", OVERFLOW_PROGRAM)],
    );
    let (tools, untrusted_revision) = running.list().await;
    assert!(!names(&tools).contains(&"script_overflow_check"));
    assert_eq!(untrusted_revision, empty);
    let (error, untrusted) = running
        .tool("script_overflow_check", json!({ "url": "https://a.test/" }))
        .await;
    assert!(error);
    assert_eq!(untrusted["code"], "scripts.untrusted");

    // Code mode off: not listed either, and the call answers script.disabled.
    fake.saved().set(
        overflow_check(true),
        &[("overflow_check", OVERFLOW_PROGRAM)],
    );
    options(fake, ScriptOptions::default());
    let mut off = overflow_check(true);
    off.enabled = false;
    fake.saved()
        .set(off, &[("overflow_check", OVERFLOW_PROGRAM)]);
    let (tools, _) = running.list().await;
    assert!(!names(&tools).contains(&"script_overflow_check"));
    let (error, disabled) = running
        .tool("script_overflow_check", json!({ "url": "https://a.test/" }))
        .await;
    assert!(error);
    assert_eq!(disabled["code"], "script.disabled");
    assert_eq!(disabled["legacyCode"], "scripts_disabled");
    assert_eq!(disabled["settingsKey"], "mcp.scripts.enabled");

    // Removed: the list is as before.
    fake.saved().set(SavedScripts::default(), &[]);
    let (_, removed) = running.list().await;
    assert_eq!(removed, empty);
    running.handle.shutdown().await;
}

/// The saved script `overflow_check` set to the fake's `program`, called: the answer's JSON.
async fn run_saved(running: &Running, program: &str) -> Value {
    running
        .fake
        .saved()
        .set(overflow_check(true), &[("overflow_check", program)]);
    running
        .tool("script_overflow_check", json!({ "url": "https://a.test/" }))
        .await
        .1
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inside_a_saved_script_the_guards_and_limits_of_script_run_hold() {
    let running = start().await;
    let fake = &running.fake;
    options(fake, on());
    let recursion = run_saved(
        &running,
        r#"{ "calls": [["script_overflow_check", { "url": "x" }]] }"#,
    )
    .await;
    assert_eq!(recursion["code"], "script.recursion");
    let inner_run = run_saved(
        &running,
        r#"{ "calls": [["script_run", { "code": "{}" }]] }"#,
    )
    .await;
    assert_eq!(inner_run["code"], "script.recursion");
    let evaluate = run_saved(
        &running,
        r#"{ "calls": [["evaluate", { "expression": "1" }]] }"#,
    )
    .await;
    assert_eq!(evaluate["code"], "evaluate.disabled");
    let flow = run_saved(
        &running,
        r#"{ "calls": [["flow_run", { "name": "login" }]] }"#,
    )
    .await;
    assert_eq!(flow["code"], "flows.untrusted");
    assert!(fake.flow_runs().is_empty());

    options(
        fake,
        ScriptOptions {
            max_calls: 1,
            ..on()
        },
    );
    let limit = run_saved(
        &running,
        r#"{ "calls": [["views_list", {}], ["views_list", {}]], "catch": true,
             "return": "answers" }"#,
    )
    .await;
    assert_eq!(limit["code"], "script.call_limit");
    options(
        fake,
        ScriptOptions {
            timeout: Duration::from_millis(200),
            ..on()
        },
    );
    let endless = run_saved(&running, r#"{ "loop": true }"#).await;
    assert_eq!(endless["code"], "script.timeout");
    running.handle.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn script_tools_finds_a_signature_directly_and_inside_a_script() {
    let running = start().await;
    let (error, found) = running
        .tool("script_tools", json!({ "query": "screenshot" }))
        .await;
    assert!(!error, "{found}");
    assert_eq!(found["tools"][0]["name"], "screenshot");
    assert!(
        found["tools"][0]["signature"]
            .as_str()
            .is_some_and(|signature| signature.starts_with("rb.screenshot({")),
        "{found}"
    );
    let (error, empty) = running.tool("script_tools", json!({})).await;
    assert!(error);
    assert_eq!(empty["code"], "args.invalid");

    // Inside a script it is one more inner call, counted as any other.
    options(&running.fake, on());
    let (error, inner) = running
        .tool(
            "script_run",
            json!({ "code": r#"{ "calls": [["script_tools", { "names": ["navigate"] }]],
                                 "return": "answers" }"# }),
        )
        .await;
    assert!(!error, "{inner}");
    assert_eq!(inner["calls"], 1);
    assert_eq!(inner["result"][0]["tools"][0]["name"], "navigate");
    running.handle.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn script_tools_with_saved_names_each_script_and_why_it_is_missing() {
    let running = start().await;
    running.fake.saved().set(overflow_check(true), &[]);
    let (error, found) = running.tool("script_tools", json!({ "saved": true })).await;
    assert!(!error, "{found}");
    assert_eq!(found["tools"], json!([]));
    assert_eq!(
        found["saved"],
        json!({ "enabled": true, "trusted": true, "scripts": [
            { "name": "overflow_check", "path": ".rbrowser/scripts/overflow_check.js",
              "state": "offered" },
            { "name": "navigate", "path": ".rbrowser/scripts/navigate.js",
              "state": "conflict", "tool": "navigate" },
            { "name": "broken", "path": ".rbrowser/scripts/broken.js", "state": "invalid",
              "reason": "script.syntax: unexpected token at line 3" }
        ] })
    );

    // Untrusted: names and states only - no description, schema or reason leaves.
    running.fake.saved().set(overflow_check(false), &[]);
    let (_, untrusted) = running
        .tool(
            "script_tools",
            json!({ "query": "screenshot", "saved": true }),
        )
        .await;
    assert_eq!(untrusted["tools"][0]["name"], "screenshot");
    assert_eq!(untrusted["saved"]["scripts"][0]["state"], "untrusted");
    let text = untrusted["saved"].to_string();
    assert!(!text.contains("horizontal overflow"), "{text}");
    assert!(!text.contains("unexpected token"), "{text}");

    // Without saved the answer is RB-110-21's.
    let (_, plain) = running
        .tool("script_tools", json!({ "query": "screenshot" }))
        .await;
    assert!(plain.get("saved").is_none(), "{plain}");
    running.handle.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn script_tools_with_saved_waits_for_the_scan_a_change_started() {
    let running = start().await;
    // Just after the start the first scan still runs: the list is the scan's, not the empty one
    // before it.
    running.fake.saved().scanning(overflow_check(false));
    let (error, found) = running.tool("script_tools", json!({ "saved": true })).await;
    assert!(!error, "{found}");
    assert_eq!(found["saved"]["enabled"], true);
    assert_eq!(found["saved"]["scripts"][0]["name"], "overflow_check");
    assert_eq!(found["saved"]["scripts"][0]["state"], "untrusted");
    assert!(
        !found["saved"].to_string().contains("horizontal overflow"),
        "{found}"
    );
    running.handle.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_saved_script_refused_before_it_ran_is_a_run_with_its_code() {
    let running = start().await;
    options(&running.fake, on());
    running.fake.saved().set(
        overflow_check(true),
        &[("overflow_check", OVERFLOW_PROGRAM)],
    );
    // `url` is required: refused before the engine, recorded without the arguments.
    let (error, answer) = running
        .tool("script_overflow_check", json!({ "secret": "s3cr3t" }))
        .await;
    assert!(error);
    assert_eq!(answer["code"], "args.invalid");
    let runs = rb_mcp::activity::SERVER.runs();
    let run = runs
        .iter()
        .find(|run| run.tool == "script_overflow_check")
        .expect("the refusal is a run");
    assert_eq!(run.outcome, "args.invalid");
    assert!(run.calls.is_empty());
    assert!(!format!("{runs:?}").contains("s3cr3t"));
    running.handle.shutdown().await;
}
