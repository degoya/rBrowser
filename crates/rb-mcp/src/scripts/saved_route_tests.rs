use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::scripts::saved::{Head, SavedEntry};
use crate::testing::FakeBackend;

fn head() -> Head {
    Head {
        description: "Answers the views with horizontal overflow.".to_owned(),
        params: json!({ "type": "object", "properties": { "url": { "type": "string" } },
                        "required": ["url"] }),
        read_only: true,
    }
}

fn scripts(names: &[&str], trusted: bool) -> SavedScripts {
    SavedScripts {
        enabled: true,
        trusted,
        entries: names
            .iter()
            .map(|name| SavedEntry {
                name: (*name).to_owned(),
                path: format!(".rbrowser/scripts/{name}.js"),
                head: Ok(head()),
            })
            .collect(),
    }
}

fn plugin(name: &str) -> PluginToolInfo {
    PluginToolInfo {
        name: name.to_owned(),
        description: "A plugin tool".to_owned(),
        input_schema: json!({ "type": "object" }),
    }
}

#[test]
fn core_tools_are_known_and_a_saved_one_is_not() {
    assert!(is_core("script_run"));
    assert!(is_core("navigate"));
    assert!(!is_core("script_overflow_check"));
}

#[test]
fn the_offered_tools_leave_out_a_name_of_a_core_or_plugin_tool() {
    let saved = scripts(&["overflow_check", "navigate", "run", "seo_audit"], true);
    let names: Vec<String> = offered_tools(&saved, &[plugin("seo_audit")])
        .into_iter()
        .map(|tool| tool.name.into_owned())
        .collect();
    assert_eq!(names, ["script_overflow_check"]);
    assert!(offered_tools(&scripts(&["overflow_check"], false), &[]).is_empty());
}

#[test]
fn the_session_lists_a_saved_script_and_a_change_is_a_new_revision() {
    let fake = Arc::new(FakeBackend::new(Vec::new()));
    let backend: Arc<dyn crate::Backend> = fake.clone();
    let cache = crate::server::ToolCache::new(backend);
    let none = cache.revision();
    assert!(
        !cache
            .server()
            .tool_router
            .has_route("script_overflow_check")
    );

    fake.saved().set(
        scripts(&["overflow_check"], true),
        &[("overflow_check", "{}")],
    );
    let added = cache.revision();
    assert_ne!(added, none, "a script added");
    let server = cache.server();
    assert!(server.tool_router.has_route("script_overflow_check"));
    let tool = server
        .tool_router
        .get("script_overflow_check")
        .expect("listed");
    assert_eq!(tool.input_schema["required"], json!(["url"]));

    let mut changed = scripts(&["overflow_check"], true);
    changed.entries[0].head = Ok(Head {
        description: "Another text.".to_owned(),
        ..head()
    });
    fake.saved().set(changed, &[]);
    let edited = cache.revision();
    assert_ne!(edited, added, "a script changed");

    fake.saved().set(scripts(&["overflow_check"], false), &[]);
    assert_eq!(cache.revision(), none, "untrusted: nothing offered");
    assert!(
        !cache
            .server()
            .tool_router
            .has_route("script_overflow_check")
    );

    fake.saved().set(SavedScripts::default(), &[]);
    assert_eq!(cache.revision(), none, "removed");
}
