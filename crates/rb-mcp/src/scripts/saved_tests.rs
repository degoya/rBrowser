use serde_json::json;

use super::*;

const OVERFLOW: &str = r#"/* {
  "description": "Navigates every view to url and answers the views with horizontal overflow.",
  "params": {
    "type": "object",
    "properties": { "url": { "type": "string" } },
    "required": ["url"]
  },
  "readOnly": true
} */
await rb.navigate({ target, url: args.url });
return [];
"#;

fn head() -> Head {
    parse(OVERFLOW).expect("the example parses")
}

fn entry(name: &str, head: Result<Head, String>) -> SavedEntry {
    SavedEntry {
        name: name.to_owned(),
        path: format!(".rbrowser/scripts/{name}.js"),
        head,
    }
}

fn nothing_taken(_: &str) -> bool {
    false
}

#[test]
fn a_head_comment_gives_description_params_and_read_only() {
    let head = head();
    assert_eq!(
        head.description,
        "Navigates every view to url and answers the views with horizontal overflow."
    );
    assert_eq!(head.params["required"], json!(["url"]));
    assert!(head.read_only);
}

#[test]
fn read_only_defaults_to_false_and_a_bom_or_blank_lines_may_lead() {
    let source = "\u{feff}\n\n/* { \"description\": \"d\", \"params\": { \"type\": \"object\" } } */\nreturn 1;";
    let head = parse(source).expect("parses");
    assert!(!head.read_only);
}

#[test]
fn a_file_without_a_valid_head_is_refused_with_its_reason() {
    let cases = [
        ("return 1;", "head"),
        ("// { \"description\": \"d\" }\nreturn 1;", "head"),
        (
            "/* { \"description\": \"d\", \"params\": { \"type\": \"object\" } }",
            "*/",
        ),
        ("/* not json */ return 1;", "JSON"),
        (
            "/* { \"params\": { \"type\": \"object\" } } */",
            "description",
        ),
        (
            "/* { \"description\": \" \", \"params\": { \"type\": \"object\" } } */",
            "description",
        ),
        ("/* { \"description\": \"d\" } */", "params"),
        (
            "/* { \"description\": \"d\", \"params\": { \"type\": \"string\" } } */",
            "object",
        ),
        ("/* { \"description\": \"d\", \"params\": [] } */", "object"),
        (
            "/* { \"description\": \"d\", \"params\": { \"type\": \"object\", \"properties\": { \"target\": {} } } } */",
            "target",
        ),
        (
            "/* { \"description\": \"d\", \"params\": { \"type\": \"object\" }, \"readOnly\": \"yes\" } */",
            "readOnly",
        ),
        (
            "/* { \"description\": \"d\", \"params\": { \"type\": \"object\" }, \"run\": 1 } */",
            "run",
        ),
    ];
    for (source, reason) in cases {
        let error = parse(source).expect_err(source);
        assert!(error.contains(reason), "{source}: {error}");
    }
}

#[test]
fn long_descriptions_schemas_and_files_are_refused() {
    let description = "d".repeat(MAX_DESCRIPTION + 1);
    let source = format!(
        "/* {{ \"description\": \"{description}\", \"params\": {{ \"type\": \"object\" }} }} */"
    );
    assert!(parse(&source).is_err());
    let property = "p".repeat(MAX_SCHEMA_BYTES);
    let source = format!(
        "/* {{ \"description\": \"d\", \"params\": {{ \"type\": \"object\", \"properties\": {{ \"{property}\": {{}} }} }} }} */"
    );
    assert!(parse(&source).is_err());
    let source = format!(
        "/* {{ \"description\": \"d\", \"params\": {{ \"type\": \"object\" }} }} */\n{}",
        " ".repeat(crate::scripts::MAX_CODE_BYTES)
    );
    assert!(parse(&source).expect_err("too long").contains("bytes"));
}

#[test]
fn names_are_lower_case_letters_digits_and_underscores_up_to_48() {
    for name in ["overflow_check", "a", "x1", &"a".repeat(MAX_NAME)] {
        assert!(valid_name(name), "{name}");
    }
    for name in [
        "",
        "Overflow",
        "over-flow",
        "over.flow",
        "../x",
        "a b",
        "\u{fc}nder",
        &"a".repeat(MAX_NAME + 1),
    ] {
        assert!(!valid_name(name), "{name}");
    }
    assert_eq!(tool_name("overflow_check"), "script_overflow_check");
    assert_eq!(
        name_of_tool("script_overflow_check"),
        Some("overflow_check")
    );
    assert_eq!(name_of_tool("script_Bad"), None);
    assert_eq!(name_of_tool("navigate"), None);
}

#[test]
fn a_name_that_shadows_a_tool_or_its_prefixed_form_conflicts() {
    let taken = |tool: &str| matches!(tool, "navigate" | "script_run" | "seo_audit");
    assert_eq!(conflict("navigate", taken), Some("navigate".to_owned()));
    assert_eq!(conflict("run", taken), Some("script_run".to_owned()));
    assert_eq!(conflict("overflow_check", taken), None);
}

#[test]
fn only_a_valid_script_without_conflict_in_a_trusted_workspace_with_code_mode_on_is_offered() {
    let mut scripts = SavedScripts {
        enabled: true,
        trusted: true,
        entries: vec![
            entry("overflow_check", Ok(head())),
            entry("broken", Err("the head is not JSON".to_owned())),
            entry("navigate", Ok(head())),
        ],
    };
    let taken = |tool: &str| tool == "navigate";
    let statuses: Vec<Status> = scripts
        .entries
        .iter()
        .map(|entry| scripts.status(entry, taken))
        .collect();
    assert_eq!(
        statuses,
        [
            Status::Offered,
            Status::Invalid("the head is not JSON".to_owned()),
            Status::Conflict("navigate".to_owned()),
        ]
    );
    let offered: Vec<&str> = scripts
        .offered(taken)
        .iter()
        .map(|(entry, _)| entry.name.as_str())
        .collect();
    assert_eq!(offered, ["overflow_check"]);

    scripts.trusted = false;
    assert_eq!(
        scripts.status(&scripts.entries[0], nothing_taken),
        Status::Untrusted
    );
    assert!(scripts.offered(nothing_taken).is_empty());
    scripts.trusted = true;
    scripts.enabled = false;
    assert_eq!(
        scripts.status(&scripts.entries[0], nothing_taken),
        Status::Disabled
    );
    assert!(scripts.offered(nothing_taken).is_empty());
}

#[test]
fn the_arguments_hold_to_required_and_to_no_additional_properties() {
    let params = head().params;
    let args = |value: serde_json::Value| value.as_object().cloned().unwrap_or_default();
    assert!(check_args(&params, &args(json!({ "url": "https://a.test/" }))).is_ok());
    assert!(check_args(&params, &args(json!({ "url": "x", "other": 1 }))).is_ok());
    let missing = check_args(&params, &args(json!({}))).expect_err("missing");
    assert!(missing.contains("url"), "{missing}");
    let closed = json!({ "type": "object", "properties": { "url": {} },
                         "additionalProperties": false });
    let unknown = check_args(&closed, &args(json!({ "url": "x", "other": 1 }))).expect_err("other");
    assert!(unknown.contains("other"), "{unknown}");
}

#[test]
fn the_tool_of_a_script_has_its_schema_with_target_its_file_and_its_hints() {
    let entry = entry("overflow_check", Ok(head()));
    let head = head();
    let tool = tool(&entry, &head);
    assert_eq!(tool.name, "script_overflow_check");
    let description = tool.description.as_deref().unwrap_or_default();
    assert!(
        description.starts_with("Navigates every view"),
        "{description}"
    );
    assert!(
        description.contains(".rbrowser/scripts/overflow_check.js"),
        "{description}"
    );
    assert_eq!(tool.input_schema["required"], json!(["url"]));
    assert!(tool.input_schema["properties"]["target"].is_object());
    let hints = tool.annotations.expect("annotated");
    assert_eq!(hints.read_only_hint, Some(true));
    let writing = Head {
        read_only: false,
        ..head
    };
    let hints = super::tool(&entry, &writing)
        .annotations
        .expect("annotated");
    assert_eq!(hints.read_only_hint, None);
    assert_eq!(hints.destructive_hint, Some(true));
    assert_eq!(hints.open_world_hint, Some(true));
}
