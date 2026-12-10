//! The Capture group's feature commands: screenshots (RB-050-03) and visual regression
//! (RB-050-04, RB-099-10).

use super::{LFS_SETUP_OMITTED, Row};
use crate::Group;

pub(super) const ROWS: &[Row] = &[
    // RB-050-03: screenshots; every mode is the MCP tool `screenshot`.
    (
        "capture.views",
        Group::Capture,
        ['C', 'S'],
        Ok("screenshot"),
    ),
    (
        "capture.full_page",
        Group::Capture,
        ['C', 'F'],
        Ok("screenshot"),
    ),
    (
        "capture.all_viewport",
        Group::Capture,
        ['C', 'A'],
        Ok("screenshot"),
    ),
    (
        "capture.element",
        Group::Capture,
        ['C', 'L'],
        Ok("screenshot"),
    ),
    (
        "capture.overview",
        Group::Capture,
        ['C', 'O'],
        Ok("screenshot"),
    ),
    (
        "capture.delay_cycle",
        Group::Capture,
        ['C', 'D'],
        Err("ui-only: UI preset; per MCP as delayMs"),
    ),
    // RB-050-04: visual regression; setting up Git LFS changes the Git configuration.
    (
        "visual.compare",
        Group::Capture,
        ['C', 'R'],
        Ok("visual_compare"),
    ),
    // RB-099-10: the comparison of the views the grid shows only; `C C` for "compare".
    (
        "visual.compare_visible",
        Group::Capture,
        ['C', 'C'],
        Ok("visual_compare"),
    ),
    (
        "visual.baseline_update",
        Group::Capture,
        ['C', 'B'],
        Ok("visual_baseline_update"),
    ),
    (
        "visual.lfs_setup",
        Group::Capture,
        ['C', 'G'],
        Err(LFS_SETUP_OMITTED),
    ),
];
