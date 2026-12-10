//! The check runner's feature commands and the findings panel (RB-060-01, RB-099-10).

use super::Row;
use crate::Group;

pub(super) const ROWS: &[Row] = &[
    // RB-060-01: the check runner and the findings panel.
    (
        "checks.run_all",
        Group::Checks,
        ['K', 'K'],
        Ok("checks_run"),
    ),
    // RB-099-10: the checks over the views the grid shows; every letter after `K` is taken.
    (
        "checks.run_visible",
        Group::Checks,
        ['K', '3'],
        Ok("checks_run"),
    ),
    (
        "panels.findings",
        Group::Panels,
        ['P', 'F'],
        Err("ui-only: findings panel; checks_run answers the findings"),
    ),
];
