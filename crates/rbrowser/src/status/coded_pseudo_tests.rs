//! The spot check of RB-110-19 ("no core failure appears as raw English text in a localized
//! notice"): a sample of core notices, each with a failure as its sites give it, formatted the
//! way the status bar does - every coded argument as its sentence - under the pseudo-locale
//! `en-XA`. A failure that still reached the notice as English text would stand in it
//! unaccented, and the test names it.

use std::collections::BTreeMap;
use std::io;

use rb_commands::CommandError;
use rb_engine::EngineError;
use rb_ipc::{CoreToShell, ErrorArg, Notification, NotificationLevel};
use rb_sync::recorder::StoreError;

use super::*;
use crate::flows::FlowError;

/// A feature's error around a system error that adds nothing to it.
#[derive(Debug, thiserror::Error)]
// Not `#[error(transparent)]`: thiserror forwards such a wrapper's `source()` to its inner
// error's source, so the chain never shows the `io::Error` itself (of_error's limit).
#[error("{0}")]
struct Wrapped(#[from] io::Error);

fn notice(key: &str, args: Vec<(&str, String)>) -> Notification {
    Notification {
        level: NotificationLevel::Error,
        message_key: key.to_owned(),
        args: args
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
        settings_key: None,
    }
}

fn with_error(key: &str, error: &(dyn std::error::Error + 'static)) -> Notification {
    notice(key, of_error(error).notice_args(ErrorArg::Error).to_vec())
}

/// The notices of the sample, built as their sites build them.
fn sample() -> Vec<Notification> {
    let mut sample = vec![
        with_error(
            "capture.notice.failed",
            &Wrapped(io::Error::from(io::ErrorKind::PermissionDenied)),
        ),
        with_error(
            "cdp.notice.failed",
            &io::Error::from(io::ErrorKind::AddrInUse),
        ),
        with_error("capture.notice.previewFailed", &EngineError::Closed),
        with_error(
            "recorder.delete.notice.failed",
            &StoreError::NotFound("login".to_owned()),
        ),
        with_error(
            "video.notice.failed",
            &CommandError::Failed("there is no active view".to_owned()),
        ),
        notice(
            "flows.notice.error",
            [
                vec![("flow", "login".to_owned())],
                FlowError::Busy("login".to_owned()).notice_args().to_vec(),
            ]
            .concat(),
        ),
        // Texts as the sites pass them; `Core::notify` codes them.
        notice(
            "sitemap.notice.failed",
            vec![(
                "error",
                "sitemap.error.busy: a sitemap capture is already running".to_owned(),
            )],
        ),
        notice(
            "envcompare.notice.failed",
            vec![(
                "error",
                "env_compare.error.too_few_environments: at least two environments are compared"
                    .to_owned(),
            )],
        ),
        notice(
            "sizes.conflict.notice",
            vec![
                ("binding", "Ctrl+Shift+1".to_owned()),
                ("breakpoint", "mobile".to_owned()),
                ("reason", "shortcuts.rejected.conflict".to_owned()),
                ("other", String::new()),
            ],
        ),
        notice(
            "visual.notice.failed",
            vec![("error", "no project is open".to_owned())],
        ),
    ];
    if let CoreToShell::Notification(failed) = crate::control::failure_notification(
        "Reload",
        &CommandError::Failed("the window is closed".to_owned()),
    ) {
        sample.push(failed);
    }
    for notification in &mut sample {
        code_errors(notification);
    }
    sample
}

/// The notice's arguments as the status bar shows them (`ui/src/notify/errorText.ts`,
/// `localArgs`): each coded one as its sentence, the coded forms dropped.
fn local_args(args: &BTreeMap<String, String>) -> Vec<(String, String)> {
    args.iter()
        .filter(|(name, _)| !name.ends_with(rb_ipc::CODED_ARG_SUFFIX))
        .map(|(name, value)| {
            let text =
                rb_ipc::coded_arg(args, name).map_or_else(|| value.clone(), |e| local_text(&e));
            (name.clone(), text)
        })
        .collect()
}

fn formatted(notification: &Notification) -> String {
    let args = local_args(&notification.args);
    let pairs: Vec<(&str, &str)> = args
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    rb_i18n::t_with(&notification.message_key, &pairs)
}

/// The English texts a localized notice must not hold: every coded failure's own text and its
/// English sentence (those with a letter the pseudo-locale accents).
fn english_of(notification: &Notification) -> Vec<String> {
    let mut texts = Vec::new();
    for arg in [ErrorArg::Error, ErrorArg::Reason] {
        let Some(error) = rb_ipc::coded_arg(&notification.args, arg.name()) else {
            continue;
        };
        texts.push(error.message.clone());
        texts.push(local_text(&error));
    }
    texts.retain(|text| text.chars().any(|c| "aeiouycnAEIOUYCN".contains(c)));
    texts
}

#[test]
fn no_core_failure_reads_as_english_text_under_the_pseudo_locale() {
    let sample = sample();
    assert!(sample.len() >= 10, "the sample holds the notices above");
    // The English side first, in the core's own language.
    rb_i18n::set_locale(rb_i18n::DEFAULT_LOCALE).expect("en is known");
    let english: Vec<(String, Vec<String>)> = sample
        .iter()
        .map(|notification| {
            let texts = english_of(notification);
            assert!(
                !texts.is_empty(),
                "{}: no coded failure in {:?}",
                notification.message_key,
                notification.args
            );
            (notification.message_key.clone(), texts)
        })
        .collect();

    rb_i18n::set_locale(rb_i18n::PSEUDO_LOCALE).expect("the pseudo-locale is known");
    let mut raw = Vec::new();
    for (notification, (key, texts)) in sample.iter().zip(&english) {
        let shown = formatted(notification);
        for text in texts {
            if shown.contains(text.as_str()) {
                raw.push(format!("{key}: {text:?} in {shown:?}"));
            }
        }
    }
    rb_i18n::set_locale(rb_i18n::DEFAULT_LOCALE).expect("en is known");
    assert!(
        raw.is_empty(),
        "English core text in a localized notice:\n{}",
        raw.join("\n")
    );
}

#[test]
fn a_free_text_is_the_one_thing_left_as_it_is() {
    let mut notification = notice(
        "engines.android.notice.add_failed",
        vec![("error", "adb: device unauthorized".to_owned())],
    );
    code_errors(&mut notification);
    assert!(
        rb_ipc::coded_arg(&notification.args, "error").is_none(),
        "a program's own message is no core text and stays as it is"
    );
}
