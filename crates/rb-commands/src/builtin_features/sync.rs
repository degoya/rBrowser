//! The Sync group's feature commands (RB-020-02, RB-020-04, RB-020-05, RB-020-06).

use super::Row;
use crate::Group;

pub(super) const ROWS: &[Row] = &[
    // RB-020-02: the SyncHub (`sync.toggle` is in `builtin`).
    ("sync.skip_next", Group::Sync, ['S', 'N'], Ok("sync_set")),
    ("sync.resync", Group::Sync, ['S', 'R'], Ok("sync_set")),
    ("sync.toggle_view", Group::Sync, ['S', 'X'], Ok("sync_set")),
    // RB-020-06: navigation sync.
    (
        "sync.toggle_view_navigation",
        Group::Sync,
        ['S', 'U'],
        Ok("sync_set"),
    ),
    // RB-020-04: scroll sync on or off (`sync_set { feature: "scroll" }`).
    (
        "sync.toggle_scroll",
        Group::Sync,
        ['S', 'C'],
        Ok("sync_set"),
    ),
    // RB-020-05: focus sync (`sync.focus`).
    ("sync.toggle_focus", Group::Sync, ['S', 'F'], Ok("sync_set")),
];
