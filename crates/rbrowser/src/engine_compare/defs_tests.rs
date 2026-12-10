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
    crate::sitemap::defs::definitions,
    crate::compare::defs::definitions,
    crate::capture::clean_defs::definitions,
    diag,
    rb_plugin_host::core_command_defs,
];

#[test]
fn the_default_passes_the_lint_against_the_reserved_list_and_the_others() {
    let mut defs = core_defs(OTHERS);
    defs.extend(definitions().expect("definitions"));
    let issues: Vec<String> = lint_defaults(&defs, builtin_reserved(), Platform::Windows)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(issues.is_empty(), "shortcut lint:\n{}", issues.join("\n"));
}

#[test]
fn the_command_is_in_capture_with_its_chord_and_tool() {
    let defs = definitions().expect("definitions");
    assert_eq!(defs.len(), 1);
    let def = &defs[0];
    assert_eq!(def.id.as_str(), ENGINES_COMMAND);
    assert_eq!(def.title_key, "commands.compare.engines");
    assert_eq!(def.group, Group::Capture);
    let chords: Vec<String> = def
        .default_bindings
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(chords, ["Ctrl+Shift+Space C Q"]);
    assert_eq!(def.mcp, McpCoverage::Covered("compare_engines".to_owned()));
}
