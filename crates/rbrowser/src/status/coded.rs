//! A failure in a notice in the person's language (RB-110-19): the coded form
//! (`rb_ipc::CoreError`, `<name>@code` beside the English text) of the error a notice's
//! `{error}`, `{reason}`, `{message}` or `{detail}` holds.
//!
//! - [`of_error`]: a typed failure - the first error in its chain the core codes (a system
//!   error, a command's, an engine's, the recordings folder's, a flow's), the outer text staying
//!   the English one; a site with the error in hand puts this beside its argument.
//! - [`of_text`]: a text - an i18n key, a handler text the core writes in many places
//!   (`the window is closed`), or a leading `<area>.error.<name>: ` code that has a sentence in
//!   the catalogue; anything else is [`DETAIL`], shown as it is (a browser's or another
//!   program's message, a plugin's text).
//! - [`code_errors`]: run by `Core::notify` on every notice - each error placeholder without a
//!   coded form gets the one [`of_text`] finds, a key standing as the reason its English sentence.
//! - [`local_text`]: the sentence in the UI language, for a text the core formats itself (a
//!   tooltip, a menu row).

use std::error::Error;

use rb_commands::CommandError;
use rb_engine::EngineError;
use rb_ipc::core_error_codes::{DETAIL, known_text};
use rb_ipc::{CoreError, ErrorArg, Notification};
use rb_sync::recorder::{ExportError, StoreError};

use crate::flows::FlowError;

/// The placeholders that hold a failure.
const ERROR_ARGS: [ErrorArg; 4] = [
    ErrorArg::Error,
    ErrorArg::Reason,
    ErrorArg::Message,
    ErrorArg::Detail,
];

/// The coded form of `error`: the failure of its chain the core codes, as long as the text around
/// it adds nothing (a wrapper whose `source()` is the error it shows) - a wrapper that says more,
/// such as the path it was writing, keeps its own text ([`of_text`]), so no context is lost
/// behind the system's code. thiserror's `#[error(transparent)]` forwards `source()` to the inner
/// error's own source, so the inner error is not in the chain: such a wrapper reads as its text.
/// The coded error's own text is the English one (a flow's is masked).
pub fn of_error(error: &(dyn Error + 'static)) -> CoreError {
    let outer = error.to_string();
    let mut link = Some(error);
    while let Some(current) = link {
        if current.to_string().trim() != outer.trim() {
            break;
        }
        if let Some(coded) = coded_type(current) {
            return coded;
        }
        link = current.source();
    }
    of_text(&outer)
}

/// The coded form of an error of a type the core codes.
fn coded_type(error: &(dyn Error + 'static)) -> Option<CoreError> {
    if let Some(io) = error.downcast_ref::<std::io::Error>() {
        return Some(CoreError::from(io));
    }
    if let Some(command) = error.downcast_ref::<CommandError>() {
        return Some(CoreError::from(command));
    }
    if let Some(engine) = error.downcast_ref::<EngineError>() {
        return Some(CoreError::from(engine));
    }
    if let Some(store) = error.downcast_ref::<StoreError>() {
        return Some(CoreError::from(store));
    }
    if let Some(export) = error.downcast_ref::<ExportError>() {
        return Some(CoreError::from(export));
    }
    error.downcast_ref::<FlowError>().map(FlowError::core_error)
}

/// The coded form of the failure text `text` (see the module); [`DETAIL`] when the core cannot
/// code it, without a code in front.
pub fn of_text(text: &str) -> CoreError {
    let text = text.trim();
    if let Some(known) = known_text(text).filter(|known| sentence(&known.code).is_some()) {
        // A key as the whole text: its English sentence (the catalogue's, whatever the UI
        // language) is the text; only the coded form is said in the UI language.
        return if known.code == text {
            CoreError::new(text, english(text))
        } else {
            known
        };
    }
    let coded_front = text
        .split_once(": ")
        .map(|(code, rest)| (catalogue_code(code), rest));
    if let Some((code, rest)) = coded_front
        && let Some(sentence) = sentence(&code)
    {
        let rest = rest.trim();
        if !sentence.contains('{') {
            return CoreError::new(code, text);
        }
        if !sentence.replace("{detail}", "").contains('{') && !rest.is_empty() {
            return CoreError::new(code, text).with("detail", rest);
        }
    }
    CoreError::detail(super::readable::without_code(text).unwrap_or(text))
}

/// The catalogue key of an error code in front of a text: an area is one word there
/// (`env_compare.error.busy` -> `envcompare.error.busy`, the area of the comparison's notices).
fn catalogue_code(code: &str) -> String {
    match code.split_once('.') {
        Some((area, rest)) => format!("{}.{rest}", area.replace('_', "")),
        None => code.to_owned(),
    }
}

/// Whether `error` says more than its text: a code other than [`DETAIL`].
pub fn is_coded(error: &CoreError) -> bool {
    error.code != DETAIL
}

/// Gives each error placeholder of `notification` that has none the coded form [`of_text`]
/// finds - a free text stays plain - and a key standing as the text its English sentence.
pub fn code_errors(notification: &mut Notification) {
    for arg in ERROR_ARGS {
        let args = &mut notification.args;
        if args.contains_key(arg.coded_name()) {
            continue;
        }
        let Some(text) = args.get(arg.name()).cloned() else {
            continue;
        };
        let coded = of_text(&text);
        if !is_coded(&coded) {
            continue;
        }
        if coded.code == text.trim() {
            args.insert(arg.name().to_owned(), coded.message.clone());
        }
        args.insert(arg.coded_name().to_owned(), coded.coded_value());
    }
}

/// `error` with its English text and its names masked (`rb_diag::redact::redact_text`) - for a
/// failure whose text may carry a URL with its credentials or a token.
pub fn redacted(error: CoreError) -> CoreError {
    CoreError {
        message: rb_diag::redact::redact_text(&error.message),
        params: error
            .params
            .into_iter()
            .map(|(name, value)| (name, rb_diag::redact::redact_text(&value)))
            .collect(),
        code: error.code,
    }
}

/// `error`'s sentence in the UI language; its English text when the catalogue has no sentence
/// for the code.
pub fn local_text(error: &CoreError) -> String {
    text_in(rb_i18n::locale(), error)
}

/// `error`'s sentence in `locale` (the English one for an MCP answer); its English text when the
/// catalogue has no sentence for the code.
pub fn text_in(locale: &str, error: &CoreError) -> String {
    if sentence(&error.code).is_none() {
        return error.message.clone();
    }
    let params: Vec<(&str, &str)> = error
        .params
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    rb_i18n::t_with_in(locale, &error.code, &params)
}

/// The English sentence of `key`, without parameters.
fn english(key: &str) -> String {
    rb_i18n::t_with_in(rb_i18n::DEFAULT_LOCALE, key, &[])
}

/// The catalogue's sentence of `code`, if it has one.
fn sentence(code: &str) -> Option<&'static str> {
    rb_i18n::core_catalogue().get(code)
}

#[cfg(test)]
#[path = "coded_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "coded_pseudo_tests.rs"]
mod pseudo_tests;
