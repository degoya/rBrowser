//! The Reload group's feature commands: the WSL helper (RB-030-04), hot reload (RB-030-05) and
//! the engines' restarts (RB-040-01, RB-040-02).

use super::Row;
use crate::Group;

pub(super) const ROWS: &[Row] = &[
    // RB-030-04: the WSL helper; MCP reports its state as `wsl_info`.
    (
        "wsl.restart_helper",
        Group::Reload,
        ['R', 'W'],
        Ok("wsl_info"),
    ),
    // RB-030-05: hot reload; `reload.all` is in `builtin`.
    ("reload.css_only", Group::Reload, ['R', 'C'], Ok("reload")),
    (
        "reload.toggle_pause",
        Group::Reload,
        ['R', 'P'],
        Err("session toggle: MCP sets reload.mode with settings_set"),
    ),
    (
        "engine.restart",
        Group::Reload,
        ['R', 'E'],
        Ok("engine_restart"),
    ),
    // RB-040-02: the Firefox windows on or off, beside `R E`'s restart (the job's `V F` is
    // view.forward, `V O` view.zoom_out); the MCP side is `engine_restart { engine: "firefox" }`.
    (
        "engine.firefox.toggle",
        Group::Reload,
        ['R', 'F'],
        Ok("engine_restart"),
    ),
];
