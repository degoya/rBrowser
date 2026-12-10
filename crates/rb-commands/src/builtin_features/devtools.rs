//! The DevTools group's feature commands (RB-010-06, RB-080-43).

use super::Row;
use crate::Group;

pub(super) const ROWS: &[Row] = &[
    // RB-010-06: DevTools.
    (
        "devtools.toggle",
        Group::Devtools,
        ['D', 'D'],
        Ok("devtools_open"),
    ),
    (
        "devtools.open",
        Group::Devtools,
        ['D', 'V'],
        Ok("devtools_open"),
    ),
    (
        "devtools.dock_cycle",
        Group::Devtools,
        ['D', 'W'],
        Err("ui-only: dock layout"),
    ),
    // RB-080-43: the page's context menu. `devtools.inspect_at { view, x, y }` opens DevTools
    // for the view and selects the node at the point; without a point it waits for a click in
    // the view (the inspect mode) - `D S`, "select an element".
    (
        "devtools.inspect_at",
        Group::Devtools,
        ['D', 'S'],
        Ok("devtools_inspect_at"),
    ),
];
