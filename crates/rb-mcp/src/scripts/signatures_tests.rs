use serde_json::json;

use super::*;

fn tool(name: &str, schema: Value) -> Tool {
    let Value::Object(schema) = schema else {
        panic!("an object schema");
    };
    Tool::new(name.to_owned(), "Does a thing to the views.", schema)
}

#[test]
fn each_tool_is_one_line_with_its_required_and_optional_arguments() {
    let tools = [
        tool(
            "navigate",
            json!({ "type": "object",
                    "properties": { "url": {}, "target": {}, "waitUntil": {} },
                    "required": ["url"] }),
        ),
        tool("views_list", json!({ "type": "object" })),
        tool(
            TOOL,
            json!({ "type": "object", "properties": { "code": {} } }),
        ),
    ];
    assert_eq!(
        signatures(&tools),
        "rb.navigate({ url, target?, waitUntil? })\nrb.views_list({})"
    );
}

#[test]
fn the_description_keeps_its_text_and_adds_only_the_common_signatures() {
    let text = description(
        "Run a script.",
        &[
            tool("reload", json!({ "type": "object" })),
            tool("hello_greet", json!({ "type": "object" })),
        ],
    );
    assert!(text.starts_with("Run a script.\n\n"), "{text}");
    assert!(text.contains("\nrb.reload({})\n"), "{text}");
    assert!(!text.contains("hello_greet"), "{text}");
    assert!(text.contains("script_tools({ query })"), "{text}");
}

#[test]
fn the_servers_script_run_names_the_common_tools_and_points_to_script_tools() {
    let plugins = crate::tools::plugins::router(vec![crate::PluginToolInfo {
        name: "hello_greet".to_owned(),
        description: "Says hello.".to_owned(),
        input_schema: json!({ "type": "object", "properties": { "name": {} } }),
    }]);
    let mut router = RbMcpServer::router() + plugins;
    let tools = router.list_all();
    describe(&mut router);
    let text = router
        .get(TOOL)
        .and_then(|tool| tool.description.clone())
        .expect("script_run is served");
    for name in COMMON {
        assert!(text.contains(&format!("rb.{name}({{")), "{name}: {text}");
    }
    assert!(!text.contains("rb.hello_greet("), "{text}");
    assert!(!text.contains("rb.script_run("), "{text}");
    assert!(text.contains(SEARCH_TOOL), "{text}");

    // RB-110-21: at most half of what every signature took (the coordinator measures it with
    // every first-party plugin loaded as well; their signatures only widen the gap).
    let base = RbMcpServer::router()
        .get(TOOL)
        .and_then(|tool| tool.description.clone())
        .unwrap_or_default();
    let every = format!("{base}\n\n{}", signatures(&tools));
    assert!(
        text.len() * 2 <= every.len(),
        "{} bytes now, {} with every signature",
        text.len(),
        every.len()
    );
}
