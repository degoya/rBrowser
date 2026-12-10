use rb_commands::lint::lint_defaults;
use rb_commands::{Platform, builtin_reserved};

use super::*;
use crate::test_support::{Defs, core_defs, diag};

/// The modules whose commands, beside the built-in and the grid's, the defaults here are
/// linted against.
const OTHERS: &[Defs] = &[
    crate::sessions::defs::definitions,
    crate::bookmarks::defs::definitions,
    diag,
    rb_plugin_host::core_command_defs,
    definitions,
];

#[test]
fn the_default_chord_passes_the_lint_and_collides_with_nothing() {
    let issues: Vec<String> =
        lint_defaults(&core_defs(OTHERS), builtin_reserved(), Platform::Windows)
            .iter()
            .map(ToString::to_string)
            .collect();
    assert!(issues.is_empty(), "shortcut lint:\n{}", issues.join("\n"));
}

#[test]
fn copy_cookies_is_leader_e_j_covered_by_cookies_copy() {
    let defs = definitions().expect("definitions");
    assert_eq!(defs.len(), 1);
    let def = &defs[0];
    assert_eq!(def.id.as_str(), "cookies.copy");
    assert_eq!(def.title_key, "commands.cookies.copy");
    assert_eq!(def.group, Group::Environments);
    let chords: Vec<String> = def
        .default_bindings
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(chords, vec!["Ctrl+Shift+Space E J".to_owned()]);
    assert_eq!(def.mcp, McpCoverage::Covered("cookies_copy".to_owned()));
}
