use std::io;

use rb_commands::CommandError;
use rb_engine::{EngineError, EngineKind, ViewId};
use rb_sync::recorder::{ExportError, StoreError};

use super::*;
use crate::CoreError;

fn params(error: &CoreError) -> Vec<(&str, &str)> {
    error
        .params
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

#[test]
fn an_io_error_is_coded_by_its_kind_and_keeps_its_text() {
    let error = CoreError::from(&io::Error::from(io::ErrorKind::NotFound));
    assert_eq!(error.code, IO_NOT_FOUND);
    assert_eq!(
        error.message,
        io::Error::from(io::ErrorKind::NotFound).to_string()
    );
    assert_eq!(
        CoreError::from(&io::Error::from(io::ErrorKind::PermissionDenied)).code,
        IO_DENIED
    );
    assert_eq!(
        CoreError::from(&io::Error::from(io::ErrorKind::AddrInUse)).code,
        IO_ADDRESS_IN_USE
    );
}

#[test]
fn an_io_error_of_another_kind_carries_the_systems_text() {
    let error = CoreError::from(&io::Error::other("the device is not ready"));
    assert_eq!(error.code, IO_FAILED);
    assert_eq!(params(&error), [("detail", "the device is not ready")]);
}

#[test]
fn a_command_error_names_the_command_and_the_binding() {
    let error = CoreError::from(&CommandError::UnknownCommand("view.nope".into()));
    assert_eq!(error.code, COMMAND_UNKNOWN);
    assert_eq!(params(&error), [("id", "view.nope")]);
    assert_eq!(error.message, "unknown command `view.nope`");
    let error = CoreError::from(&CommandError::Conflict {
        binding: "Ctrl+Shift+1".into(),
        other: "view.reload".into(),
    });
    assert_eq!(error.code, COMMAND_CONFLICT);
    assert_eq!(
        params(&error),
        [("binding", "Ctrl+Shift+1"), ("other", "view.reload")]
    );
}

#[test]
fn a_reserved_binding_is_coded_by_its_reason_key() {
    let error = CoreError::from(&CommandError::Reserved("shortcuts.reserved.browser".into()));
    assert_eq!(error.code, "shortcuts.reserved.browser");
    // A reason that is no key falls back to the general sentence.
    let error = CoreError::from(&CommandError::Reserved("Ctrl+T".into()));
    assert_eq!(error.code, COMMAND_RESERVED);
}

#[test]
fn a_failed_command_keeps_its_handlers_text_as_the_detail() {
    // A text the table of known texts does not hold ("no project is open" is one it does).
    let error = CoreError::from(&CommandError::Failed(
        "the recording is still running".into(),
    ));
    assert_eq!(error.code, COMMAND_FAILED);
    assert_eq!(
        params(&error),
        [("detail", "the recording is still running")]
    );
    assert_eq!(
        error.message,
        "command failed: the recording is still running"
    );
}

#[test]
fn a_failed_command_with_a_known_text_has_its_code() {
    let error = CoreError::from(&CommandError::Failed("the window is closed".into()));
    assert_eq!(error.code, IPC_WINDOW_CLOSED);
    assert!(error.params.is_empty());
    assert_eq!(error.message, "command failed: the window is closed");
    assert_eq!(
        CoreError::from(&CommandError::Failed("no project is open".into())).code,
        NO_PROJECT
    );
}

#[test]
fn a_failed_command_whose_text_is_a_key_is_coded_by_it() {
    let error = CoreError::from(&CommandError::Failed("reload.error.notStarted".into()));
    assert_eq!(error.code, "reload.error.notStarted");
    // A key with a text after it is no key: the whole text is the detail.
    let error = CoreError::from(&CommandError::Failed(
        "sitemap.error.busy: a sitemap capture is already running".into(),
    ));
    assert_eq!(error.code, COMMAND_FAILED);
}

#[test]
fn an_engine_error_names_the_view_and_the_engine() {
    let error = CoreError::from(&EngineError::UnknownView(ViewId(7)));
    assert_eq!(error.code, ENGINE_UNKNOWN_VIEW);
    assert_eq!(params(&error), [("view", "7")]);
    let error = CoreError::from(&EngineError::Unsupported {
        engine: EngineKind::Firefox,
        feature: "reduced motion".into(),
    });
    assert_eq!(error.code, ENGINE_UNSUPPORTED);
    assert_eq!(
        params(&error),
        [("engine", "Firefox"), ("feature", "reduced motion")]
    );
    assert_eq!(CoreError::from(&EngineError::Closed).code, ENGINE_CLOSED);
}

#[test]
fn a_recording_store_error_names_the_recording() {
    let error = CoreError::from(&StoreError::NotFound("login".into()));
    assert_eq!(error.code, RECORDER_NOT_FOUND);
    assert_eq!(params(&error), [("name", "login")]);
    assert_eq!(
        CoreError::from(&StoreError::Exists("login".into())).code,
        RECORDER_EXISTS
    );
    assert_eq!(
        CoreError::from(&StoreError::BadName("../x".into())).code,
        RECORDER_BAD_NAME
    );
    let error = CoreError::from(&StoreError::BadDir(".git".into()));
    assert_eq!(error.code, RECORDER_BAD_DIR);
    assert_eq!(params(&error), [("dir", ".git")]);
}

#[test]
fn a_recording_store_error_on_the_disk_is_the_io_code() {
    let error = CoreError::from(&StoreError::Io(io::Error::from(io::ErrorKind::NotFound)));
    assert_eq!(error.code, IO_NOT_FOUND);
}

#[test]
fn a_recording_in_another_format_names_both_versions() {
    let error = CoreError::from(&StoreError::Format(ExportError::Version(9)));
    assert_eq!(error.code, RECORDER_VERSION);
    assert_eq!(error.params.get("version").map(String::as_str), Some("9"));
    assert!(error.params.contains_key("expected"));
    let error = CoreError::from(&ExportError::Unsupported {
        step: 3,
        reason: "a drag".into(),
    });
    assert_eq!(error.code, RECORDER_UNSUPPORTED_STEP);
    assert_eq!(params(&error), [("detail", "a drag"), ("step", "3")]);
}

#[test]
fn every_code_is_a_key_of_the_errors_family() {
    for code in ALL {
        assert!(code.starts_with("errors."), "{code}");
        assert!(
            CoreError::from_failure_message(&CoreError::new(*code, "x").failure_message())
                .is_some(),
            "{code}"
        );
    }
}

#[test]
fn a_known_text_has_its_code_and_any_other_none() {
    assert_eq!(
        known_text("the window is closed").map(|error| error.code),
        Some(IPC_WINDOW_CLOSED.to_owned())
    );
    assert_eq!(
        known_text("reload.error.notStarted").map(|error| error.code),
        Some("reload.error.notStarted".to_owned()),
        "a text that is a key is coded by it"
    );
    assert_eq!(
        known_text("no project is open").map(|error| error.message),
        Some("no project is open".to_owned()),
        "the English text stays"
    );
    assert_eq!(known_text("the disk spun down"), None);
}
