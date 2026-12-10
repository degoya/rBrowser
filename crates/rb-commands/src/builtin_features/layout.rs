//! The Layout group's feature commands (RB-010-12) and the breakpoint analyser's (RB-010-13).

use super::{Row, ZOOM_TO_FIT_OMITTED};
use crate::Group;

pub(super) const ROWS: &[Row] = &[
    // RB-010-12: layout presets, focus mode, zoom and pan.
    (
        "layout.focus_mode",
        Group::Layout,
        ['L', 'F'],
        Ok("layout_set"),
    ),
    (
        "layout.focus_next",
        Group::Layout,
        ['L', ']'],
        Ok("layout_set"),
    ),
    (
        "layout.focus_prev",
        Group::Layout,
        ['L', '['],
        Ok("layout_set"),
    ),
    (
        "layout.zoom_to_fit",
        Group::Layout,
        ['L', 'Z'],
        Err(ZOOM_TO_FIT_OMITTED),
    ),
    // RB-010-13: the breakpoint analyser (`breakpoints.analyze` is in `builtin`).
    (
        "breakpoints.append_detected",
        Group::Breakpoints,
        ['B', 'N'],
        Ok("breakpoints_apply"),
    ),
];
