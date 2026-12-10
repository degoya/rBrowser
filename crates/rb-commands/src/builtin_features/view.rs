//! The View group's feature commands: emulation per view (RB-010-05), the external windows
//! (RB-040-01), the WebKit windows (RB-040-04) and the throttling of hidden views (RB-020-09).

use super::{EXTERNAL_WINDOWS_OMITTED, Row};
use crate::Group;

pub(super) const ROWS: &[Row] = &[
    // RB-010-05: emulation per view.
    (
        "emulation.set",
        Group::View,
        ['V', 'E'],
        Ok("emulation_set"),
    ),
    (
        "emulation.toggle_color_scheme",
        Group::View,
        ['V', 'C'],
        Ok("emulation_set"),
    ),
    (
        "emulation.toggle_reduced_motion",
        Group::View,
        ['V', 'M'],
        Ok("emulation_set"),
    ),
    (
        "emulation.reset_view",
        Group::View,
        ['V', 'R'],
        Ok("emulation_set"),
    ),
    // RB-040-01: the external windows of Firefox and WebKit; arrange is `V D` ("distribute":
    // `V A` is the address bar's).
    (
        "view.external.arrange",
        Group::View,
        ['V', 'D'],
        Err(EXTERNAL_WINDOWS_OMITTED),
    ),
    (
        "view.external.raise",
        Group::View,
        ['V', 'W'],
        Err(EXTERNAL_WINDOWS_OMITTED),
    ),
    // RB-040-04: WebKit windows on or off for the session (`engines.webkit.enabled` is the
    // default); MCP reaches WebKit views through every core tool and `engine_restart`.
    (
        "engine.webkit.toggle",
        Group::View,
        ['V', 'K'],
        Ok("engine_restart"),
    ),
    // RB-020-09: throttling of hidden views on or off (`performance.throttleHidden`); the job's
    // `V P` is the command palette's.
    (
        "performance.toggle_throttle",
        Group::View,
        ['V', 'Q'],
        Ok("settings_set"),
    ),
];
