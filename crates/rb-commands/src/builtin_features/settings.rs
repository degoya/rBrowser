//! The Settings group's feature commands: workspace trust (RB-010-09), projects (RB-010-11,
//! RB-100-21), the About page (RB-010-18) and Settings > Plugins (RB-080-51).

use super::{PROJECT_FOLDER_OMITTED, Row, TRUST_OMITTED};
use crate::Group;

pub(super) const ROWS: &[Row] = &[
    // RB-010-09: workspace trust. `trust.grant` opens the dialog; only its button trusts.
    (
        "trust.show",
        Group::Settings,
        [',', 'T'],
        Err(TRUST_OMITTED),
    ),
    (
        "trust.grant",
        Group::Settings,
        [',', 'G'],
        Err(TRUST_OMITTED),
    ),
    (
        "trust.revoke",
        Group::Settings,
        [',', 'V'],
        Err(TRUST_OMITTED),
    ),
    // RB-010-11: the CLI's counterpart in the app.
    (
        "project.open_recent",
        Group::Settings,
        [',', 'P'],
        Ok("project_open"),
    ),
    // RB-100-21: a project folder from the app, without a terminal.
    (
        "project.open",
        Group::Settings,
        [',', 'F'],
        Err(PROJECT_FOLDER_OMITTED),
    ),
    (
        "project.new",
        Group::Settings,
        [',', 'B'],
        Err(PROJECT_FOLDER_OMITTED),
    ),
    // RB-010-18: the About page; MCP answers its facts as `app_info`.
    ("app.about", Group::Settings, [',', 'A'], Ok("app_info")),
    // RB-080-51: Settings > Plugins (`X` as the plugins' leader group); MCP reads the same
    // list as `plugins_list`.
    (
        "settings.open_plugins",
        Group::Settings,
        [',', 'X'],
        Ok("plugins_list"),
    ),
];
