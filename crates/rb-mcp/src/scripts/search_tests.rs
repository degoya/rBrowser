use serde_json::json;

use super::*;
use crate::RbMcpServer;

fn tool(name: &str, description: &str, schema: Value) -> Tool {
    let Value::Object(schema) = schema else {
        panic!("an object schema");
    };
    Tool::new(name.to_owned(), description.to_owned(), schema)
}

fn names(answer: &Answer) -> Vec<&str> {
    answer.tools.iter().map(|tool| tool.name.as_str()).collect()
}

fn session() -> Vec<Tool> {
    RbMcpServer::router().list_all()
}

#[test]
fn a_query_for_screenshot_answers_its_signature_first_and_only_hits() {
    let answer = search(&session(), "screenshot", &[]);
    let first = &answer.tools[0];
    assert_eq!(first.name, "screenshot");
    assert!(first.signature.starts_with("rb.screenshot({"), "{first:?}");
    assert!(!first.description.is_empty());
    for found in &answer.tools {
        let text = format!("{} {}", found.name, found.description).to_lowercase();
        let tool = session()
            .into_iter()
            .find(|tool| tool.name == found.name)
            .expect("a tool of the session");
        let full = tool
            .description
            .as_deref()
            .unwrap_or_default()
            .to_lowercase();
        assert!(
            text.contains("screenshot") || full.contains("screenshot"),
            "{} is no hit",
            found.name
        );
    }
    assert!(answer.tools.len() <= MAX_RESULTS);
}

#[test]
fn a_name_beats_a_part_of_a_name_beats_a_description() {
    let tools = [
        tool(
            "view_metrics",
            "Answers the sizes.",
            json!({ "type": "object" }),
        ),
        tool(
            "views_list",
            "Lists every view.",
            json!({ "type": "object" }),
        ),
        tool(
            "reload",
            "Loads every view again.",
            json!({ "type": "object" }),
        ),
        tool("view", "The view.", json!({ "type": "object" })),
    ];
    let answer = search(&tools, "view", &[]);
    assert_eq!(
        names(&answer),
        ["view", "view_metrics", "views_list", "reload"]
    );
    assert_eq!(answer.more, 0);
    assert!(search(&tools, "", &[]).tools.is_empty());
    assert!(search(&tools, "nothing", &[]).tools.is_empty());
}

#[test]
fn names_come_first_and_an_unknown_name_is_named() {
    let answer = search(
        &session(),
        "",
        &[
            "navigate".to_owned(),
            "nope".to_owned(),
            "navigate".to_owned(),
        ],
    );
    assert_eq!(names(&answer), ["navigate"]);
    assert_eq!(answer.unknown, ["nope"]);
    let both = search(&session(), "reload", &["navigate".to_owned()]);
    assert_eq!(names(&both)[..2], ["navigate", "reload"]);
}

#[test]
fn script_run_and_saved_scripts_are_never_found() {
    let tools = [
        tool(TOOL, "Run a script.", json!({ "type": "object" })),
        tool(
            "script_overflow_check",
            "A saved script.",
            json!({ "type": "object" }),
        ),
        tool(
            SEARCH_TOOL,
            "Find a script's tools.",
            json!({ "type": "object" }),
        ),
    ];
    let answer = search(&tools, "script", &[TOOL.to_owned()]);
    assert_eq!(names(&answer), [SEARCH_TOOL]);
    assert_eq!(answer.unknown, [TOOL]);
}

#[test]
fn at_most_twenty_come_back_and_more_says_how_many_did_not() {
    let tools: Vec<Tool> = (0..25)
        .map(|index| {
            tool(
                &format!("tool_{index:02}"),
                "Does a thing.",
                json!({ "type": "object" }),
            )
        })
        .collect();
    let answer = search(&tools, "tool", &[]);
    assert_eq!(answer.tools.len(), MAX_RESULTS);
    assert_eq!(answer.more, 5);
    assert_eq!(answer.tools[0].name, "tool_00");
}

#[test]
fn each_argument_has_its_type_and_an_optional_one_a_question_mark() {
    let schema = json!({
        "type": "object",
        "properties": {
            "url": { "type": "string" },
            "target": { "anyOf": [{ "type": "string" }, { "type": "integer" }] },
            "waitUntil": { "enum": ["load", "domcontentloaded"] },
            "views": { "type": "array", "items": { "type": "integer" } },
            "clip": { "$ref": "#/$defs/Clip" },
            "free": {},
            "timeoutMs": { "type": ["integer", "null"] }
        },
        "required": ["url"]
    });
    let answer = search(
        &[tool("navigate", "Loads a page. More text.", schema)],
        "",
        &["navigate".to_owned()],
    );
    let found = &answer.tools[0];
    assert_eq!(found.description, "Loads a page.");
    assert_eq!(
        Value::Object(found.params.clone()),
        json!({
            "url": "string",
            "target?": "string|integer",
            "waitUntil?": "\"load\"|\"domcontentloaded\"",
            "views?": "integer[]",
            "clip?": "object",
            "free?": "any",
            "timeoutMs?": "integer|null"
        })
    );
}

#[test]
fn a_long_first_sentence_is_cut() {
    let long = "a".repeat(400);
    let answer = search(
        &[tool("long", &long, json!({ "type": "object" }))],
        "long",
        &[],
    );
    let description = &answer.tools[0].description;
    assert!(description.ends_with("..."), "{description}");
    assert!(description.chars().count() <= 160);
}

#[test]
fn every_common_tool_is_a_core_tool() {
    let core = RbMcpServer::tool_names();
    for name in COMMON {
        assert!(core.iter().any(|tool| tool == name), "{name}");
    }
}

#[test]
fn without_saved_the_answer_has_no_saved_field_and_with_it_the_list_of_the_page() {
    let plain = search(&session(), "screenshot", &[]);
    assert!(plain.saved.is_none());
    let wire = serde_json::to_value(&plain).expect("serialises");
    assert!(wire.get("saved").is_none(), "{wire}");

    let saved = crate::scripts::saved::SavedScripts {
        enabled: true,
        trusted: false,
        entries: vec![crate::scripts::saved::SavedEntry {
            name: "overflow_check".to_owned(),
            path: ".rbrowser/scripts/overflow_check.js".to_owned(),
            head: Ok(crate::scripts::saved::Head {
                description: "Not for an untrusted reader.".to_owned(),
                params: json!({ "type": "object" }),
                read_only: false,
            }),
        }],
    };
    let with = plain.with_saved(&saved, &[]);
    let wire = serde_json::to_value(&with).expect("serialises");
    assert_eq!(
        wire["saved"],
        json!({ "enabled": true, "trusted": false, "scripts": [
            { "name": "overflow_check", "path": ".rbrowser/scripts/overflow_check.js",
              "state": "untrusted" }
        ] })
    );
    assert_eq!(
        wire["saved"]["scripts"],
        serde_json::to_value(crate::scripts::saved_list::list(&saved, &[])).expect("serialises"),
        "the same entries as the shell's list"
    );
    assert!(!wire.to_string().contains("untrusted reader"));
}
