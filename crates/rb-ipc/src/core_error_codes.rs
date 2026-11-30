//! The codes of the core's common failures (RB-110-19): the system's, the command registry's, the
//! views' and the recordings folder's errors as [`CoreError`]s. Every code is an i18n key under
//! `errors.*`; the English texts are in `locales/en.json`. A parameter named
//! `detail` is a text the core cannot code - the system's own (in the system's language), a CDP
//! message, a handler's free text - and is shown as it is.

use std::io;

use rb_commands::CommandError;
use rb_engine::{EngineError, EngineKind};
use rb_sync::recorder::{ExportError, RECORDING_VERSION, StoreError};

use crate::CoreError;
use crate::core_error::is_key;

/// The file or folder does not exist.
pub const IO_NOT_FOUND: &str = "errors.io.not_found";
/// The system refused the access.
pub const IO_DENIED: &str = "errors.io.denied";
/// The file or folder exists already.
pub const IO_EXISTS: &str = "errors.io.exists";
/// Another program holds the address (a port).
pub const IO_ADDRESS_IN_USE: &str = "errors.io.address_in_use";
/// The operation took too long.
pub const IO_TIMED_OUT: &str = "errors.io.timed_out";
/// The disk is full.
pub const IO_DISK_FULL: &str = "errors.io.disk_full";
/// Any other system error; `detail` is the system's text.
pub const IO_FAILED: &str = "errors.io.failed";

/// A text the core cannot code, shown as it is; `detail` (RB-110-19).
pub const DETAIL: &str = "errors.detail";

/// A stub of a contract not implemented yet.
pub const NOT_IMPLEMENTED: &str = "errors.not_implemented";
/// No project is open.
pub const NO_PROJECT: &str = "errors.no_project";

/// The window closed before the query was answered.
pub const IPC_WINDOW_CLOSED: &str = "errors.ipc.window_closed";
/// The core is not ready for queries yet.
pub const IPC_NOT_READY: &str = "errors.ipc.not_ready";
/// A query from another page than the shell's.
pub const IPC_REFUSED_ORIGIN: &str = "errors.ipc.refused_origin";
/// The request does not parse; `detail` is the parser's text.
pub const IPC_BAD_REQUEST: &str = "errors.ipc.bad_request";
/// A request the core does not answer (yet); `request` is its type.
pub const IPC_NOT_HANDLED: &str = "errors.ipc.not_handled";

/// The command id breaks the format; `id`.
pub const COMMAND_INVALID_ID: &str = "errors.command.invalid_id";
/// No command has the id; `id`.
pub const COMMAND_UNKNOWN: &str = "errors.command.unknown";
/// The id is registered twice; `id`.
pub const COMMAND_DUPLICATE: &str = "errors.command.duplicate";
/// The shortcut does not parse; `binding`.
pub const COMMAND_INVALID_BINDING: &str = "errors.command.invalid_binding";
/// The shortcut is reserved (a reason that is no key of its own).
pub const COMMAND_RESERVED: &str = "errors.command.reserved";
/// Another command has the shortcut; `binding`, `other`.
pub const COMMAND_CONFLICT: &str = "errors.command.conflict";
/// The arguments do not fit; `detail`.
pub const COMMAND_INVALID_ARGS: &str = "errors.command.invalid_args";
/// The command ran and failed; `detail`.
pub const COMMAND_FAILED: &str = "errors.command.failed";
/// The reservation list in the binary does not parse; `detail`.
pub const COMMAND_RESERVED_LIST: &str = "errors.command.reserved_list";

/// No view has the id; `view`.
pub const ENGINE_UNKNOWN_VIEW: &str = "errors.engine.unknown_view";
/// The view's engine cannot do it; `engine`, `feature`.
pub const ENGINE_UNSUPPORTED: &str = "errors.engine.unsupported";
/// A CDP command failed; `method`, `number` (CDP's code), `detail`.
pub const ENGINE_CDP: &str = "errors.engine.cdp";
/// The browser or its connection is gone.
pub const ENGINE_CLOSED: &str = "errors.engine.closed";
/// The engine cannot run; `engine`, `detail`.
pub const ENGINE_UNAVAILABLE: &str = "errors.engine.unavailable";
/// Invalid input; `detail`.
pub const ENGINE_INVALID: &str = "errors.engine.invalid";
/// The grid has no view.
pub const ENGINE_NO_VIEW: &str = "errors.engine.no_view";
/// No view is the active one.
pub const ENGINE_NO_ACTIVE_VIEW: &str = "errors.engine.no_active_view";

/// The SyncHub does not run.
pub const SYNC_NOT_STARTED: &str = "errors.sync.not_started";

/// The handlers' most frequent texts of a failed command (`CommandError::Failed`) and their codes:
/// written once each in many handlers, coded here instead of in every one.
const KNOWN_FAILURES: &[(&str, &str)] = &[
    ("the window is closed", IPC_WINDOW_CLOSED),
    ("no project is open", NO_PROJECT),
    ("open a project first", NO_PROJECT),
    ("there is no view", ENGINE_NO_VIEW),
    ("there is no active view", ENGINE_NO_ACTIVE_VIEW),
    ("sync is not started", SYNC_NOT_STARTED),
];

/// The recordings folder lies outside `.rbrowser/` or in a protected folder; `dir`.
pub const RECORDER_BAD_DIR: &str = "errors.recorder.bad_dir";
/// The recording name breaks the rules; `name`.
pub const RECORDER_BAD_NAME: &str = "errors.recorder.bad_name";
/// A recording of the name exists; `name`.
pub const RECORDER_EXISTS: &str = "errors.recorder.exists";
/// No recording of the name; `name`.
pub const RECORDER_NOT_FOUND: &str = "errors.recorder.not_found";
/// The file is not a recording; `detail`.
pub const RECORDER_INVALID: &str = "errors.recorder.invalid";
/// A recording of another format version; `version`, `expected`.
pub const RECORDER_VERSION: &str = "errors.recorder.version";
/// An exporter cannot express a step; `step`, `detail`.
pub const RECORDER_UNSUPPORTED_STEP: &str = "errors.recorder.unsupported_step";

/// Every code of this module (the test holds each to the key shape).
pub const ALL: &[&str] = &[
    IO_NOT_FOUND,
    IO_DENIED,
    IO_EXISTS,
    IO_ADDRESS_IN_USE,
    IO_TIMED_OUT,
    IO_DISK_FULL,
    IO_FAILED,
    DETAIL,
    NOT_IMPLEMENTED,
    NO_PROJECT,
    IPC_WINDOW_CLOSED,
    IPC_NOT_READY,
    IPC_REFUSED_ORIGIN,
    IPC_BAD_REQUEST,
    IPC_NOT_HANDLED,
    COMMAND_INVALID_ID,
    COMMAND_UNKNOWN,
    COMMAND_DUPLICATE,
    COMMAND_INVALID_BINDING,
    COMMAND_RESERVED,
    COMMAND_CONFLICT,
    COMMAND_INVALID_ARGS,
    COMMAND_FAILED,
    COMMAND_RESERVED_LIST,
    ENGINE_UNKNOWN_VIEW,
    ENGINE_UNSUPPORTED,
    ENGINE_CDP,
    ENGINE_CLOSED,
    ENGINE_UNAVAILABLE,
    ENGINE_INVALID,
    ENGINE_NO_VIEW,
    ENGINE_NO_ACTIVE_VIEW,
    SYNC_NOT_STARTED,
    RECORDER_BAD_DIR,
    RECORDER_BAD_NAME,
    RECORDER_EXISTS,
    RECORDER_NOT_FOUND,
    RECORDER_INVALID,
    RECORDER_VERSION,
    RECORDER_UNSUPPORTED_STEP,
];

impl From<&io::Error> for CoreError {
    fn from(error: &io::Error) -> Self {
        let message = error.to_string();
        let code = match error.kind() {
            io::ErrorKind::NotFound => IO_NOT_FOUND,
            io::ErrorKind::PermissionDenied => IO_DENIED,
            io::ErrorKind::AlreadyExists => IO_EXISTS,
            io::ErrorKind::AddrInUse => IO_ADDRESS_IN_USE,
            io::ErrorKind::TimedOut => IO_TIMED_OUT,
            io::ErrorKind::StorageFull => IO_DISK_FULL,
            _ => return CoreError::new(IO_FAILED, message.clone()).with("detail", message),
        };
        CoreError::new(code, message)
    }
}

impl From<&CommandError> for CoreError {
    fn from(error: &CommandError) -> Self {
        let message = error.to_string();
        let coded = |code: &str, name: &str, value: &str| {
            CoreError::new(code, message.clone()).with(name, value)
        };
        match error {
            CommandError::NotImplemented => CoreError::new(NOT_IMPLEMENTED, message),
            CommandError::InvalidId(id) => coded(COMMAND_INVALID_ID, "id", id),
            CommandError::UnknownCommand(id) => coded(COMMAND_UNKNOWN, "id", id),
            CommandError::Duplicate(id) => coded(COMMAND_DUPLICATE, "id", id),
            CommandError::InvalidBinding(binding) => {
                coded(COMMAND_INVALID_BINDING, "binding", binding)
            }
            // The reason is an i18n key of its own (`shortcuts.reserved.*`).
            CommandError::Reserved(reason) if is_key(reason) => {
                CoreError::new(reason.as_str(), message)
            }
            CommandError::Reserved(_) => CoreError::new(COMMAND_RESERVED, message),
            CommandError::Conflict { binding, other } => CoreError::new(COMMAND_CONFLICT, message)
                .with("binding", binding.as_str())
                .with("other", other.as_str()),
            CommandError::InvalidArgs(detail) => coded(COMMAND_INVALID_ARGS, "detail", detail),
            CommandError::Failed(detail) => failed(detail, message),
            CommandError::ReservedList(detail) => coded(COMMAND_RESERVED_LIST, "detail", detail),
        }
    }
}

impl From<&EngineError> for CoreError {
    fn from(error: &EngineError) -> Self {
        let message = error.to_string();
        match error {
            EngineError::NotImplemented => CoreError::new(NOT_IMPLEMENTED, message),
            EngineError::UnknownView(view) => {
                CoreError::new(ENGINE_UNKNOWN_VIEW, message).with("view", view.to_string())
            }
            EngineError::Unsupported { engine, feature } => {
                CoreError::new(ENGINE_UNSUPPORTED, message)
                    .with("engine", product_name(*engine))
                    .with("feature", feature.as_str())
            }
            EngineError::Cdp {
                method,
                code,
                message: detail,
            } => CoreError::new(ENGINE_CDP, message)
                .with("method", method.as_str())
                .with("number", code.to_string())
                .with("detail", detail.as_str()),
            EngineError::Closed => CoreError::new(ENGINE_CLOSED, message),
            EngineError::Unavailable { engine, reason } => {
                CoreError::new(ENGINE_UNAVAILABLE, message)
                    .with("engine", product_name(*engine))
                    .with("detail", reason.as_str())
            }
            EngineError::Invalid(detail) => {
                CoreError::new(ENGINE_INVALID, message).with("detail", detail.as_str())
            }
        }
    }
}

impl From<&StoreError> for CoreError {
    fn from(error: &StoreError) -> Self {
        let message = error.to_string();
        match error {
            StoreError::BadDir(dir) => {
                CoreError::new(RECORDER_BAD_DIR, message).with("dir", dir.as_str())
            }
            StoreError::BadName(name) => {
                CoreError::new(RECORDER_BAD_NAME, message).with("name", name.as_str())
            }
            StoreError::Exists(name) => {
                CoreError::new(RECORDER_EXISTS, message).with("name", name.as_str())
            }
            StoreError::NotFound(name) => {
                CoreError::new(RECORDER_NOT_FOUND, message).with("name", name.as_str())
            }
            StoreError::Io(io) => CoreError::from(io),
            StoreError::Format(format) => CoreError::from(format),
        }
    }
}

impl From<&ExportError> for CoreError {
    fn from(error: &ExportError) -> Self {
        let message = error.to_string();
        match error {
            ExportError::Invalid(detail) => {
                CoreError::new(RECORDER_INVALID, message).with("detail", detail.as_str())
            }
            ExportError::Version(version) => CoreError::new(RECORDER_VERSION, message)
                .with("version", version.to_string())
                .with("expected", RECORDING_VERSION.to_string()),
            ExportError::Unsupported { step, reason } => {
                CoreError::new(RECORDER_UNSUPPORTED_STEP, message)
                    .with("step", step.to_string())
                    .with("detail", reason.as_str())
            }
        }
    }
}

/// The code of a failure text the core writes in many places: an i18n key as it is
/// (`reload.error.notStarted`), a known handler text (`the window is closed`) by its code; the
/// text stays the English one. `None` for any other text.
#[must_use]
pub fn known_text(text: &str) -> Option<CoreError> {
    if is_key(text) {
        return Some(CoreError::new(text, text));
    }
    KNOWN_FAILURES
        .iter()
        .find(|(known, _)| *known == text)
        .map(|(_, code)| CoreError::new(*code, text))
}

/// A failed command's `detail`: a known text by its code ([`known_text`]), any other text inside
/// [`COMMAND_FAILED`].
fn failed(detail: &str, message: String) -> CoreError {
    match known_text(detail) {
        Some(known) => CoreError { message, ..known },
        None => CoreError::new(COMMAND_FAILED, message).with("detail", detail),
    }
}

/// The engine's product name, the same in every language.
fn product_name(engine: EngineKind) -> &'static str {
    match engine {
        EngineKind::Chromium => "Chromium",
        EngineKind::Firefox => "Firefox",
        EngineKind::Webkit => "WebKit",
        EngineKind::Android => "Android",
        EngineKind::Safari => "Safari",
        EngineKind::Ios => "iOS",
    }
}

#[cfg(test)]
#[path = "core_error_codes_tests.rs"]
mod tests;
