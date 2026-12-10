use super::*;

#[test]
fn every_command_has_a_leader_chord_and_an_mcp_entry() {
    let definitions = definitions().expect("valid ids");
    let ids: Vec<&str> = definitions.iter().map(|def| def.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "view.zoom_fit_all",
            "view.zoom_in",
            "view.zoom_out",
            "view.focus_next",
            "view.focus_prev",
            "app.reload_config"
        ]
    );
    for def in &definitions {
        assert!(matches!(def.default_bindings[0], Binding::Leader(_)));
        assert_eq!(def.title_key, format!("commands.{}", def.id.as_str()));
        assert!(
            matches!(&def.mcp, McpCoverage::Omitted(reason) if reason.starts_with("ui-only")),
            "{:?}",
            def.mcp
        );
    }
    assert_eq!(
        definitions[0].default_bindings[0].to_string(),
        "Ctrl+Shift+Space V Z"
    );
}

#[test]
fn no_two_commands_share_a_chord() {
    let definitions = definitions().expect("valid ids");
    let mut chords: Vec<String> = definitions
        .iter()
        .flat_map(|def| def.default_bindings.iter().map(ToString::to_string))
        .collect();
    let count = chords.len();
    chords.sort();
    chords.dedup();
    assert_eq!(chords.len(), count);
}

/// One command per key pair, in the View group, covered by no tool.
fn test_definitions(ids: &[(&str, char)]) -> Result<Vec<CommandDef>, CommandError> {
    ids.iter()
        .map(|(id, key)| {
            Ok(CommandDef {
                id: CommandId::new(id)?,
                title_key: format!("commands.{id}"),
                group: Group::View,
                default_bindings: vec![Binding::Leader(Chord {
                    keys: vec![Key::Char('V'), Key::Char(*key)],
                })],
                mcp: McpCoverage::Omitted("test".to_owned()),
            })
        })
        .collect()
}

fn command(id: &str) -> CommandId {
    CommandId::new(id).expect("a valid id")
}

#[test]
fn register_all_runs_each_command_with_its_owner_id_and_args() {
    let mut registry = CommandRegistry::new();
    let owner = Arc::new("owner".to_owned());
    let refused = register_all(
        &mut registry,
        &owner,
        test_definitions(&[("test.one", 'A'), ("test.two", 'B')]),
        |owner: &Arc<String>, id: &str, args: Value| {
            Ok(json!({ "owner": owner.as_str(), "id": id, "args": args }))
        },
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(
        registry.dispatch(&command("test.two"), json!({ "a": 1 })),
        Ok(json!({ "owner": "owner", "id": "test.two", "args": { "a": 1 } }))
    );
    assert_eq!(
        registry.dispatch(&command("test.one"), Value::Null),
        Ok(json!({ "owner": "owner", "id": "test.one", "args": null }))
    );
}

#[test]
fn a_command_after_its_owner_is_gone_says_the_window_is_closed() {
    let mut registry = CommandRegistry::new();
    let owner = Arc::new(0_u8);
    let refused = register_all(
        &mut registry,
        &owner,
        test_definitions(&[("test.one", 'A')]),
        |_: &Arc<u8>, _: &str, _: Value| Ok(Value::Null),
    );
    assert!(refused.is_empty(), "{refused:?}");
    drop(owner);
    assert_eq!(
        registry.dispatch(&command("test.one"), Value::Null),
        Err(CommandError::Failed("the window is closed".to_owned()))
    );
    assert_eq!(
        window_closed().to_string(),
        "command failed: the window is closed"
    );
}

#[test]
fn register_all_returns_the_definitions_error_and_the_registrys_refusals() {
    let mut registry = CommandRegistry::new();
    let owner = Arc::new(());
    let run = |_: &Arc<()>, _: &str, _: Value| -> Result<Value, CommandError> { Ok(Value::Null) };
    let broken = register_all(
        &mut registry,
        &owner,
        Err(CommandError::InvalidId("Bad".to_owned())),
        run,
    );
    assert_eq!(broken, vec![CommandError::InvalidId("Bad".to_owned())]);
    assert!(
        register_all(
            &mut registry,
            &owner,
            test_definitions(&[("test.one", 'A')]),
            run
        )
        .is_empty()
    );
    let twice = register_all(
        &mut registry,
        &owner,
        test_definitions(&[("test.one", 'C'), ("test.two", 'B')]),
        run,
    );
    assert_eq!(twice, vec![CommandError::Duplicate("test.one".to_owned())]);
    assert!(registry.get(&command("test.two")).is_some());
}

#[derive(Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TestArgs {
    view_id: String,
    #[serde(default)]
    count: Option<u32>,
}

#[test]
fn parse_args_reads_the_arguments_in_place() {
    let args = json!({ "viewId": "v1", "count": 2 });
    assert_eq!(
        parse_args::<TestArgs>(&args),
        Ok(TestArgs {
            view_id: "v1".to_owned(),
            count: Some(2)
        })
    );
    assert_eq!(args, json!({ "viewId": "v1", "count": 2 }));
}

#[test]
fn parse_args_fails_with_the_text_from_value_gave() {
    for args in [
        json!({}),
        json!({ "viewId": 3 }),
        json!({ "viewId": "v1", "other": true }),
        json!({ "viewId": "v1", "count": -1 }),
        json!([1, 2]),
        Value::Null,
    ] {
        let expected = serde_json::from_value::<TestArgs>(args.clone())
            .expect_err("invalid on purpose")
            .to_string();
        assert_eq!(
            parse_args::<TestArgs>(&args),
            Err(CommandError::InvalidArgs(expected)),
            "{args}"
        );
    }
}
