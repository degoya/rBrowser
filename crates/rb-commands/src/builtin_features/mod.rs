//! The core commands of the feature jobs: ids, groups, default leader chords and MCP mapping,
//! defined here once so the lint holds them against the reserved list and each other. One module
//! per topic holds its rows (`TOPICS`). The handlers live with the job in `crates/rbrowser`
//! (`crate::features` routes to them); until a job lands, its commands answer
//! `CommandError::NotImplemented`.

mod capture;
mod checks;
mod devtools;
mod flows;
mod layout;
mod reload;
mod settings;
mod sync;
mod view;

use crate::{Binding, Chord, CommandDef, CommandId, Group, Key, McpCoverage};

/// Why the trust commands have no MCP tool: a trust decision is a human's.
pub const TRUST_OMITTED: &str = "protected: trust only via UI";
/// `project.open` and `project.new` (RB-100-21): the folder is a person's choice.
pub const PROJECT_FOLDER_OMITTED: &str = "ui-only: the person picks the folder in the native dialog; project_open opens a recent project";

/// Why the external window commands have no MCP tool (RB-040-01).
pub const EXTERNAL_WINDOWS_OMITTED: &str = "desktop window layout, no use to an agent";

/// Why `visual.lfs_setup` has no MCP tool: it changes the Git configuration (RB-050-04).
pub const LFS_SETUP_OMITTED: &str = "protected: changes the Git configuration; only the user";

/// Why `recorder.check` has no MCP tool (RB-090-60).
pub const RECORDER_CHECK_OMITTED: &str =
    "ui-only: the element under the person's pointer; an agent writes its checks into the flow";

/// Why `panels.recorder` has no MCP tool (RB-090-60).
pub const RECORDER_PANEL_OMITTED: &str =
    "ui-only: the Recorder panel; recorder_export and the recording files serve agents";

/// Why `recorder.delete` has no MCP tool (RB-090-91).
pub const RECORDER_DELETE_OMITTED: &str =
    "protected: deleting project files is the person's; an agent never deletes a recording";

/// Why `recorder.pick_element` has no MCP tool (RB-092-01).
pub const RECORDER_PICK_OMITTED: &str = "ui-only: the person clicks the element; \
     recorder_step_add takes a point (x, y) and names the element there";

/// Why `layout.zoom_to_fit` has no MCP tool of its own (RB-090-63): on the canvas
/// `canvas_zoom` `"fit"` runs it; in the other modes it only undoes a hand zoom of the window.
pub const ZOOM_TO_FIT_OMITTED: &str = "ui-only: fits every view into the window; on the canvas \
     MCP canvas_zoom \"fit\" runs it, the other modes have no hand zoom an agent sets";

/// One row: id, group, the keys after the leader, MCP tool (`Ok`) or why there is none (`Err`).
type Row = (
    &'static str,
    Group,
    [char; 2],
    Result<&'static str, &'static str>,
);

/// The rows of every topic, in this order.
const TOPICS: &[&[Row]] = &[
    view::ROWS,
    devtools::ROWS,
    settings::ROWS,
    layout::ROWS,
    reload::ROWS,
    checks::ROWS,
    capture::ROWS,
    sync::ROWS,
    flows::ROWS,
];

/// The numbered families: id prefix, group, group key; `<prefix>.1` ... `<prefix>.9` on
/// `Leader <group key> 1` ... `9`, all covered by the MCP tool.
const NUMBERED: &[(&str, Group, char, &str)] = &[
    // RB-010-12: the layout presets and environments in config order.
    ("layout.preset", Group::Layout, 'L', "layout_set"),
    (
        "environments.switch",
        Group::Environments,
        'E',
        "environment_set",
    ),
];

/// The definitions: the rows in table order, then each numbered family 1 to 9. The title key
/// is `commands.<id>`.
pub fn definitions() -> Vec<CommandDef> {
    let rows = TOPICS
        .iter()
        .flat_map(|rows| rows.iter())
        .map(|(id, group, keys, mcp)| {
            def(
                id,
                *group,
                *keys,
                match mcp {
                    Ok(tool) => McpCoverage::Covered((*tool).to_owned()),
                    Err(reason) => McpCoverage::Omitted((*reason).to_owned()),
                },
            )
        });
    let numbered = NUMBERED.iter().flat_map(|(prefix, group, key, tool)| {
        ('1'..='9').map(move |digit| {
            def(
                &format!("{prefix}.{digit}"),
                *group,
                [*key, digit],
                McpCoverage::Covered((*tool).to_owned()),
            )
        })
    });
    rows.chain(numbered).collect()
}

fn def(id: &str, group: Group, keys: [char; 2], mcp: McpCoverage) -> CommandDef {
    CommandDef {
        id: CommandId::new(id).expect("the table's ids are checked by builtin_features_tests"),
        title_key: format!("commands.{id}"),
        group,
        default_bindings: vec![Binding::Leader(Chord {
            keys: keys.iter().map(|key| Key::Char(*key)).collect(),
        })],
        mcp,
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
