use rb_commands::lint::lint_defaults;
use rb_commands::{Platform, builtin_reserved};

use super::*;
use crate::test_support::{Defs, core_defs, diag};

/// The modules whose commands, beside the built-in and the grid's, the defaults here are
/// linted against.
const OTHERS: &[Defs] = &[
    crate::sessions::defs::definitions,
    crate::breakpoint_keys::definitions,
    crate::bookmarks::definitions,
    crate::flows::definitions,
    crate::vitals::defs::definitions,
    diag,
    rb_plugin_host::core_command_defs,
];

#[test]
fn the_defaults_pass_the_lint_against_the_reserved_list_and_the_others() {
    let mut defs = core_defs(OTHERS);
    defs.extend(definitions().expect("definitions"));
    let issues: Vec<String> = lint_defaults(&defs, builtin_reserved(), Platform::Windows)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(issues.is_empty(), "shortcut lint:\n{}", issues.join("\n"));
}

#[test]
fn both_commands_sit_in_the_panels_group_without_a_tool_of_their_own() {
    let defs = definitions().expect("definitions");
    let summary: Vec<(String, Vec<String>, McpCoverage)> = defs
        .iter()
        .map(|def| {
            (
                def.id.as_str().to_owned(),
                def.default_bindings
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
                def.mcp.clone(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (
                TOGGLE_BAR.to_owned(),
                vec!["Ctrl+Shift+Space P S".to_owned()],
                McpCoverage::Omitted(TOGGLE_OMITTED.to_owned())
            ),
            (
                HISTORY.to_owned(),
                vec!["Ctrl+Shift+Space P L".to_owned()],
                McpCoverage::Omitted(HISTORY_OMITTED.to_owned())
            ),
        ]
    );
    assert!(defs.iter().all(|def| def.group == Group::Panels));
    assert!(defs.iter().all(|def| is_own(def.id.as_str())));
    assert!(!is_own("status.other"));
}
