use std::collections::BTreeMap;
use std::io;

use rb_commands::CommandError;
use rb_engine::EngineError;
use rb_ipc::core_error_codes::{
    DETAIL, ENGINE_CLOSED, IO_DENIED, IO_NOT_FOUND, IPC_WINDOW_CLOSED, NO_PROJECT,
};
use rb_ipc::{Notification, NotificationLevel};

use crate::flows::FlowError;

use super::*;

/// A wrapper that adds nothing to the system error it carries.
#[derive(Debug, thiserror::Error)]
// Not `#[error(transparent)]`: thiserror forwards such a wrapper's `source()` to its inner
// error's source, so the chain never shows the `io::Error` itself (of_error's limit).
#[error("{0}")]
struct Transparent(#[from] io::Error);

/// A wrapper that says more than its source: the file it was writing.
#[derive(Debug, thiserror::Error)]
#[error("writing {path}: {source}")]
struct WithPath {
    path: String,
    #[source]
    source: io::Error,
}

/// A feature's error with nothing the core codes inside.
#[derive(Debug, thiserror::Error)]
#[error("{text}", text = crate::commands::WINDOW_CLOSED)]
struct Plain;

fn notice(args: &[(&str, &str)]) -> Notification {
    Notification {
        level: NotificationLevel::Error,
        message_key: "capture.notice.failed".to_owned(),
        args: args
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        settings_key: None,
    }
}

#[test]
fn a_system_error_is_coded_by_its_kind() {
    let error = io::Error::from(io::ErrorKind::NotFound);
    let coded = of_error(&error);
    assert_eq!(coded.code, IO_NOT_FOUND);
    assert_eq!(coded.message, error.to_string());
}

#[test]
fn a_wrapper_that_adds_nothing_is_coded_by_its_source() {
    let error = Transparent(io::Error::from(io::ErrorKind::PermissionDenied));
    let coded = of_error(&error);
    assert_eq!(coded.code, IO_DENIED);
    assert_eq!(coded.message, error.to_string());
}

#[test]
fn a_wrapper_with_its_own_context_keeps_it() {
    let error = WithPath {
        path: "C:\\shots\\home.png".to_owned(),
        source: io::Error::from(io::ErrorKind::PermissionDenied),
    };
    let coded = of_error(&error);
    assert_eq!(
        coded.code, DETAIL,
        "the path must not get lost behind the system's code"
    );
    assert_eq!(coded.message, error.to_string());
    assert_eq!(
        coded.params.get("detail").map(String::as_str),
        Some(error.to_string().as_str())
    );
}

#[test]
fn a_coded_error_keeps_its_masked_text() {
    let error = FlowError::Proxy("http://bob:pa55@proxy.local:3128/ refused".to_owned());
    let coded = of_error(&error);
    assert_eq!(coded.code, "errors.flows.proxy");
    assert!(!coded.message.contains("pa55"), "{}", coded.message);
    assert!(
        !coded.params.values().any(|value| value.contains("pa55")),
        "{:?}",
        coded.params
    );
}

#[test]
fn engine_and_command_errors_have_their_codes() {
    assert_eq!(of_error(&EngineError::Closed).code, ENGINE_CLOSED);
    let failed = CommandError::Failed("no project is open".to_owned());
    assert_eq!(of_error(&failed).code, NO_PROJECT);
}

#[test]
fn an_error_with_nothing_coded_inside_is_read_as_its_text() {
    assert_eq!(of_error(&Plain).code, IPC_WINDOW_CLOSED);
}

#[test]
fn a_known_text_has_its_code() {
    let coded = of_text(crate::commands::WINDOW_CLOSED);
    assert_eq!(coded.code, IPC_WINDOW_CLOSED);
    assert_eq!(coded.message, crate::commands::WINDOW_CLOSED);
}

#[test]
fn a_text_whose_code_has_a_sentence_is_coded_by_it() {
    let coded = of_text("sitemap.error.busy: a sitemap capture is already running");
    assert_eq!(coded.code, "sitemap.error.busy");
    assert!(coded.params.is_empty());
    let coded = of_text("sitemap.error.unknown_env: staging");
    assert_eq!(coded.code, "sitemap.error.unknown_env");
    assert_eq!(
        coded.params.get("detail").map(String::as_str),
        Some("staging"),
        "a sentence with {{detail}} takes the text after the code"
    );
}

#[test]
fn a_code_with_a_two_word_area_finds_the_sentence_of_the_one_word_area() {
    let coded = of_text("env_compare.error.busy: another comparison is running");
    assert_eq!(coded.code, "envcompare.error.busy");
    assert_eq!(
        coded.message,
        "env_compare.error.busy: another comparison is running"
    );
    assert_eq!(
        of_text("engine_compare.error.no_project: no project is open").code,
        "enginecompare.error.no_project"
    );
}

#[test]
fn a_free_text_is_its_detail_without_a_code_in_front() {
    let coded = of_text("net::ERR_NAME_NOT_RESOLVED");
    assert_eq!(coded.code, DETAIL);
    assert_eq!(
        coded.params.get("detail").map(String::as_str),
        Some("net::ERR_NAME_NOT_RESOLVED")
    );
    let coded = of_text("sitemap.error.no_such_code: the text");
    assert_eq!(coded.code, DETAIL);
    assert_eq!(
        coded.params.get("detail").map(String::as_str),
        Some("the text")
    );
    assert!(!is_coded(&of_text("anything a browser said")));
    assert!(is_coded(&of_text(crate::commands::WINDOW_CLOSED)));
}

#[test]
fn a_reason_that_is_a_key_reads_as_its_sentence() {
    let coded = of_text("shortcuts.rejected.conflict");
    assert_eq!(coded.code, "shortcuts.rejected.conflict");
    assert_eq!(coded.message, "Already bound to another command");
}

#[test]
fn the_plain_text_of_a_key_stays_english_under_another_locale() {
    rb_i18n::set_locale(rb_i18n::PSEUDO_LOCALE).expect("the pseudo-locale is known");
    let message = of_text("shortcuts.rejected.conflict").message;
    let local = local_text(&of_text("shortcuts.rejected.conflict"));
    rb_i18n::set_locale(rb_i18n::DEFAULT_LOCALE).expect("en is known");
    assert_eq!(message, "Already bound to another command");
    assert_ne!(local, message, "only the coded form is localized");
}

#[test]
fn a_notice_gets_the_coded_form_of_each_error_argument_it_lacks() {
    let mut notification = notice(&[
        ("error", crate::commands::WINDOW_CLOSED),
        ("reason", "shortcuts.rejected.conflict"),
        ("message", "net::ERR_ABORTED"),
        ("name", crate::commands::WINDOW_CLOSED),
    ]);
    code_errors(&mut notification);
    let args = &notification.args;
    assert_eq!(
        rb_ipc::coded_arg(args, "error").map(|error| error.code),
        Some(IPC_WINDOW_CLOSED.to_owned())
    );
    assert_eq!(
        args.get("reason").map(String::as_str),
        Some("Already bound to another command"),
        "a key as the reason becomes its English sentence"
    );
    assert_eq!(
        rb_ipc::coded_arg(args, "reason").map(|error| error.code),
        Some("shortcuts.rejected.conflict".to_owned())
    );
    assert!(
        !args.contains_key("message@code"),
        "a free text stays plain"
    );
    assert!(
        !args.contains_key("name@code"),
        "only error placeholders are read"
    );
}

#[test]
fn a_coded_form_the_site_gave_stays() {
    let given = CoreError::new(IO_DENIED, crate::commands::WINDOW_CLOSED);
    let mut args = BTreeMap::new();
    given.put_arg(&mut args, "error");
    let mut notification = Notification {
        args,
        ..notice(&[])
    };
    code_errors(&mut notification);
    assert_eq!(
        rb_ipc::coded_arg(&notification.args, "error").map(|error| error.code),
        Some(IO_DENIED.to_owned())
    );
}

#[test]
fn the_local_text_is_the_sentence_and_the_english_text_without_one() {
    assert_eq!(
        local_text(&of_text(crate::commands::WINDOW_CLOSED)),
        rb_i18n::t("errors.ipc.window_closed")
    );
    assert_eq!(
        local_text(&CoreError::new("nothing.error.here", "as it was")),
        "as it was"
    );
}
