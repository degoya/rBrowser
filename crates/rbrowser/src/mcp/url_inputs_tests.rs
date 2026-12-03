//! Every URL an MCP tool takes, held to this module (security review w28): the tools come from
//! the generated `schema/mcp-tools.v1.json` (`RB_UPDATE_SCHEMA=1 ... mcp_tools_file`), so a new
//! tool with a `url`, `urls` or `...Url` input fails here until it is listed - in [`POLICED`]
//! with the file that calls `url_policy` for it, or in [`OWN_CHECK`] with where its URL is held
//! instead and why. A listed tool the schema does not have yet (one on another branch) is
//! skipped, so the table holds before and after its merge.
//!
//! The scan follows `$ref`s into the tool's `$defs` and `anyOf`/`oneOf`/`allOf`. A free payload
//! (any JSON value, or an object of any keys) hides its URLs from the scan (RB-090-06, S4: a
//! recorder step's `action` held a `navigate` URL), so a tool with one is listed too: in
//! [`POLICED`], [`OWN_CHECK`] or [`FREE_PAYLOAD`] with why nothing in it loads unchecked.

use std::path::Path;

use serde_json::Value;

/// Tools whose URL goes through `crate::mcp::url_policy`, and the source file (below
/// `crates/rbrowser/src/`) that calls it for them.
const POLICED: &[(&str, &str)] = &[
    // `view.navigate`, checked per target by the MCP backend.
    ("navigate", "mcp/backend.rs"),
    // RB-094-03: an agent compares the pages `navigate` may load.
    ("compare_engines", "engine_compare/plan.rs"),
    // RB-094-10: `checks.run_all`'s `url` and `breakpoints.analyze`'s `urls`, checked by the
    // MCP backend like `navigate`'s (`url_policy::check_command`).
    ("checks_run", "mcp/backend.rs"),
    ("breakpoints_detect", "mcp/backend.rs"),
    // RB-090-06 (S4): a step's `navigate` and `waitForUrl` URL, in the free `action`/`patch`.
    ("recorder_step_add", "recorder/steps.rs"),
    ("recorder_step_update", "recorder/steps.rs"),
    // RB-090-06 (S4): every step a recording plays for an agent - a file edited by hand, a draft.
    ("recorder_play", "recorder/play.rs"),
    ("recorder_step_try", "recorder/play.rs"),
];

/// Tools whose URL is held elsewhere, with where and why.
const OWN_CHECK: &[(&str, &str)] = &[
    (
        "sitemap_capture",
        "sitemap::plan: an http(s) site or sitemap, or a project-relative list file inside the \
         project; `urls` only pages its discovery found (sitemap::discovery::chosen)",
    ),
    (
        "sitemap_discover",
        "sitemap::plan::source, as sitemap_capture's url: an http(s) site or sitemap, or a \
         project-relative list file inside the project",
    ),
    (
        "network_compose",
        "network_rules::document::parse_request: an http(s) URL only (`web_url`); off until a \
         person allows compose from MCP",
    ),
    (
        "network_continue",
        "network_rules::document::parse_edits: an http(s) URL only (`web_url`), and edits only \
         while mcp.allowEvaluate is on",
    ),
    (
        "network_repeat",
        "network_rules::document::parse_edits: an http(s) URL only (`web_url`); off until a \
         person allows compose from MCP",
    ),
];

/// Tools with a free payload, and why no URL in it loads unchecked.
const FREE_PAYLOAD: &[(&str, &str)] = &[
    (
        "breakpoint_add",
        "a breakpoint's fields (size, device, emulation): rb-config's schema, no page in them",
    ),
    (
        "breakpoint_update",
        "a breakpoint's fields (size, device, emulation): rb-config's schema, no page in them",
    ),
    (
        "emulation_set",
        "emulation fields (user agent, locale, network, ...): no page in them",
    ),
    (
        "bus_send",
        "a message the pages' bus delivers to their scripts; nothing is loaded from it",
    ),
    (
        "config_set",
        "a config value: rb-config's check holds startUrl and environments[].url to http(s), \
         the analyser takes only http(s) pages (analyzer::run)",
    ),
    (
        "settings_set",
        "a user setting: the settings' checks; no setting is a page a view loads",
    ),
    ("layout_set", "the views' height: a number or `fit`"),
    (
        "script_run",
        "the script's own argument: the script reaches the app only through the MCP tools, each \
         held here",
    ),
];

fn repo() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// Whether a property name is a URL input: `url`, `urls`, `href`, or ending in `Url`/`Urls`.
fn is_url_name(name: &str) -> bool {
    matches!(name, "url" | "urls" | "href") || name.ends_with("Url") || name.ends_with("Urls")
}

/// Whether a property takes free JSON: any value (no type, no structure), or an object of any
/// keys (`type: object` without `properties`).
fn is_free(schema: &Value) -> bool {
    let structured = [
        "$ref",
        "properties",
        "items",
        "anyOf",
        "oneOf",
        "allOf",
        "enum",
        "const",
    ]
    .iter()
    .any(|key| schema.get(key).is_some());
    let object = |kind: &Value| kind == "object";
    !structured
        && schema.is_object()
        && match schema.get("type") {
            None => true,
            Some(Value::Array(kinds)) => kinds.iter().any(object),
            Some(kind) => object(kind),
        }
}

/// What the scan finds in a tool's input.
#[derive(Debug, Default)]
struct Inputs {
    /// A property named as a URL.
    url: bool,
    /// A property of free JSON.
    free: bool,
}

fn scan(schema: &Value, defs: &Value, depth: u8, found: &mut Inputs) {
    if depth > 16 {
        return;
    }
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        if let Some(target) = reference
            .strip_prefix("#/$defs/")
            .and_then(|name| defs.get(name))
        {
            scan(target, defs, depth + 1, found);
        }
        return;
    }
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        for (name, value) in properties {
            found.url |= is_url_name(name);
            found.free |= is_free(value);
            scan(value, defs, depth + 1, found);
        }
    }
    for key in ["items", "additionalProperties"] {
        if let Some(inner) = schema.get(key).filter(|inner| inner.is_object()) {
            scan(inner, defs, depth + 1, found);
        }
    }
    for key in ["anyOf", "oneOf", "allOf"] {
        for inner in schema
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            scan(inner, defs, depth + 1, found);
        }
    }
}

fn inputs(schema: &Value) -> Inputs {
    let mut found = Inputs::default();
    let defs = schema.get("$defs").cloned().unwrap_or(Value::Null);
    scan(schema, &defs, 0, &mut found);
    found
}

fn tools() -> Vec<(String, Inputs)> {
    let text = std::fs::read_to_string(repo().join("schema/mcp-tools.v1.json"))
        .expect("the generated tool list");
    let value: Value = serde_json::from_str(&text).expect("JSON");
    value["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|tool| {
            let name = tool["name"].as_str().unwrap_or_default().to_owned();
            (name, inputs(&tool["inputSchema"]))
        })
        .collect()
}

fn listed(name: &str, tables: &[&[(&str, &str)]]) -> bool {
    tables
        .iter()
        .any(|table| table.iter().any(|(tool, _)| *tool == name))
}

#[test]
fn every_tool_that_takes_a_url_is_listed() {
    let unlisted: Vec<String> = tools()
        .into_iter()
        .filter(|(name, inputs)| inputs.url && !listed(name, &[POLICED, OWN_CHECK]))
        .map(|(name, _)| name)
        .collect();
    assert!(
        unlisted.is_empty(),
        "MCP tools take a URL without passing url_policy or naming their own check: {unlisted:?}"
    );
    assert!(
        tools()
            .iter()
            .any(|(name, inputs)| name == "navigate" && inputs.url),
        "the scan finds navigate's url"
    );
}

/// RB-090-06 (S4): a free payload is no blind spot of the scan.
#[test]
fn every_tool_with_a_free_payload_is_listed() {
    let unlisted: Vec<String> = tools()
        .into_iter()
        .filter(|(name, inputs)| inputs.free && !listed(name, &[POLICED, OWN_CHECK, FREE_PAYLOAD]))
        .map(|(name, _)| name)
        .collect();
    assert!(
        unlisted.is_empty(),
        "MCP tools take free JSON that may hold a URL, without naming where it is held: \
         {unlisted:?}"
    );
    let found = |tool: &str| {
        tools()
            .into_iter()
            .any(|(name, inputs)| name == tool && inputs.free)
    };
    assert!(
        found("recorder_step_add"),
        "the scan sees the step's free action"
    );
    assert!(!found("navigate"), "navigate's url is no free payload");
}

/// The scan follows a `$ref` into the tool's `$defs`.
#[test]
fn the_scan_follows_a_reference() {
    let schema = serde_json::json!({
        "type": "object",
        "properties": { "request": { "$ref": "#/$defs/Request" } },
        "$defs": { "Request": { "type": "object", "properties": { "url": { "type": "string" } } } }
    });
    assert!(inputs(&schema).url);
    assert!(!inputs(&schema).free);
    let free = serde_json::json!({ "type": "object", "properties": { "action": {} } });
    assert!(inputs(&free).free);
}

#[test]
fn every_policed_tool_still_calls_the_policy() {
    let present = tools();
    for (tool, file) in POLICED {
        if !present.iter().any(|(name, _)| name == tool) {
            continue;
        }
        let source = std::fs::read_to_string(repo().join("crates/rbrowser/src").join(file))
            .unwrap_or_else(|error| panic!("{file} for {tool}: {error}"));
        assert!(
            source.contains("url_policy"),
            "{tool}: {file} no longer calls url_policy"
        );
    }
}

#[test]
fn navigate_refuses_what_the_policy_refuses() {
    for (command, args) in [
        (
            super::NAVIGATE,
            serde_json::json!({ "url": "file:///etc/passwd" }),
        ),
        (
            super::CHECKS_RUN,
            serde_json::json!({ "url": "file:///etc/passwd" }),
        ),
        (
            super::ANALYZE,
            serde_json::json!({ "urls": ["file:///etc/passwd"] }),
        ),
    ] {
        let refused = super::check_command(command, &args, Some(Path::new("/project")));
        assert!(refused.is_err(), "{command}");
    }
}
