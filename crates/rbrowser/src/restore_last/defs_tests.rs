use rb_commands::lint::lint_defaults;
use rb_commands::{Platform, builtin_reserved};

use super::*;
use crate::test_support::{Defs, core_defs, diag};

/// The modules whose commands, beside the built-in and the grid's, the defaults here are
/// linted against.
const OTHERS: &[Defs] = &[
    crate::sessions::defs::definitions,
    crate::bookmarks::definitions,
    crate::sidecar::definitions,
    crate::breakpoint_keys::definitions,
    diag,
    rb_plugin_host::core_command_defs,
];

#[test]
fn the_chord_passes_the_lint_against_the_reserved_list_and_the_other_commands() {
    let mut defs = core_defs(OTHERS);
    defs.extend(definitions().expect("definitions"));
    let issues: Vec<String> = lint_defaults(&defs, builtin_reserved(), Platform::Windows)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(issues.is_empty(), "shortcut lint:\n{}", issues.join("\n"));
}

#[test]
fn the_command_has_its_chord_group_title_and_tool() {
    let defs = definitions().expect("definitions");
    let [def] = defs.as_slice() else {
        panic!("one command: {defs:?}");
    };
    assert_eq!(def.id.as_str(), "views.restore_last");
    assert_eq!(def.title_key, "commands.views.restore_last");
    assert_eq!(def.group, Group::Reload);
    let bindings: Vec<String> = def
        .default_bindings
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(bindings, ["Ctrl+Shift+Space R L"]);
    assert_eq!(
        def.mcp,
        McpCoverage::Covered("views_restore_last".to_owned())
    );
}
