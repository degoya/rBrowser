//! The Flows group's feature commands: the recorder (RB-050-01, RB-050-02, RB-090-60,
//! RB-090-66, RB-090-91) and the recording editor (RB-092-01).

use super::{
    RECORDER_CHECK_OMITTED, RECORDER_DELETE_OMITTED, RECORDER_PANEL_OMITTED, RECORDER_PICK_OMITTED,
    Row,
};
use crate::Group;

pub(super) const ROWS: &[Row] = &[
    // RB-050-01: the recorder; `recorder.pause` is `recorder_stop` with `pause: true`.
    (
        "recorder.start",
        Group::Flows,
        ['F', 'S'],
        Ok("recorder_start"),
    ),
    (
        "recorder.stop",
        Group::Flows,
        ['F', 'T'],
        Ok("recorder_stop"),
    ),
    (
        "recorder.pause",
        Group::Flows,
        ['F', 'P'],
        Ok("recorder_stop"),
    ),
    // RB-050-02: the recorder's export through the `recorder-export` plugin.
    (
        "recorder.export_flow",
        Group::Flows,
        ['F', 'W'],
        Ok("recorder_export"),
    ),
    (
        "recorder.export_spec",
        Group::Flows,
        ['F', 'E'],
        Ok("recorder_export"),
    ),
    // RB-090-66: a stored recording played through the flows runner, without an export; `Y`
    // for plaY (`F P` pauses the recorder, `F R` runs a flow).
    (
        "recorder.play",
        Group::Flows,
        ['F', 'Y'],
        Ok("recorder_play"),
    ),
    // RB-090-60: a check step from the page menu (the shortcut picks the element) and the
    // Recorder panel - in the Flows group: `P R` is the network panel's, `P W` the PWA panel's.
    (
        "recorder.check",
        Group::Flows,
        ['F', 'K'],
        Err(RECORDER_CHECK_OMITTED),
    ),
    (
        "panels.recorder",
        Group::Flows,
        ['F', 'V'],
        Err(RECORDER_PANEL_OMITTED),
    ),
    // RB-090-91: a stored recording deleted, the person's (`F D` deletes a flow); reMove.
    (
        "recorder.delete",
        Group::Flows,
        ['F', 'M'],
        Err(RECORDER_DELETE_OMITTED),
    ),
    // RB-092-01: the recording editor - New step, Just this one, from Here, continUe, Bypass, pIck.
    (
        "recorder.step_add",
        Group::Flows,
        ['F', 'N'],
        Ok("recorder_step_add"),
    ),
    (
        "recorder.step_try",
        Group::Flows,
        ['F', 'J'],
        Ok("recorder_step_try"),
    ),
    (
        "recorder.play_from",
        Group::Flows,
        ['F', 'H'],
        Ok("recorder_play"),
    ),
    (
        "recorder.continue_from",
        Group::Flows,
        ['F', 'U'],
        Ok("recorder_start"),
    ),
    (
        "recorder.step_toggle",
        Group::Flows,
        ['F', 'B'],
        Ok("recorder_step_toggle"),
    ),
    (
        "recorder.pick_element",
        Group::Flows,
        ['F', 'I'],
        Err(RECORDER_PICK_OMITTED),
    ),
];
