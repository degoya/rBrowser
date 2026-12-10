//! A core error a person reads (RB-110-19): an i18n key with its parameters, beside the English
//! text - the pattern of the checks' failures (`CheckFailure`'s `code` and `params`) for every
//! failure the shell shows. Mirrored in `ui/src/ipc/coreError.ts`.
//!
//! **On the wire.**
//! - A failed query: `onFailure(code, message)` carries [`CoreError::failure_message`], the JSON
//!   object `{"code", "params", "message"}`; the shell's `IpcError` takes it apart, so its
//!   `message` stays the English text and a page shows `t(code, params)`. A plain message (every
//!   failure not switched yet) reads as before.
//! - A notification's argument: [`CoreError::put_arg`] sets the placeholder to the English text
//!   (the message log, the history, the MCP answers keep it) and `<placeholder>@code` to
//!   `{"code", "params"}`; the status bar shows the coded form in the person's language.
//!
//! The codes are keys under `errors.*` (`core_error_codes.rs`, the texts in
//! `locales/en.json`), or a feature's own key. MCP answers stay English: they
//! take the text, never the code.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// The suffix of the notification argument that carries the coded form of the one it extends.
pub const CODED_ARG_SUFFIX: &str = "@code";

/// A failure as a code with parameters, and its English text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreError {
    /// The i18n key of the sentence.
    pub code: String,
    /// Values for the sentence's `{name}` placeholders.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, String>,
    /// The English text: the log line, the MCP answer, the fallback of a page without the key.
    pub message: String,
}

/// A notice placeholder a failure fills, and the name of its coded form beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorArg {
    /// `{error}`.
    Error,
    /// `{reason}`.
    Reason,
    /// `{message}`.
    Message,
    /// `{detail}`.
    Detail,
}

impl ErrorArg {
    /// The placeholder's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Reason => "reason",
            Self::Message => "message",
            Self::Detail => "detail",
        }
    }

    /// The name of its coded form: the name and [`CODED_ARG_SUFFIX`].
    #[must_use]
    pub const fn coded_name(self) -> &'static str {
        match self {
            Self::Error => "error@code",
            Self::Reason => "reason@code",
            Self::Message => "message@code",
            Self::Detail => "detail@code",
        }
    }
}

/// The coded form beside a notification argument: the text is the argument itself.
#[derive(Serialize, Deserialize)]
struct Coded {
    code: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    params: BTreeMap<String, String>,
}

impl CoreError {
    /// The error `code` with the English text `message` and no parameters yet.
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            params: BTreeMap::new(),
            message: message.into(),
        }
    }

    /// A text the core cannot code - a browser's or another program's message, a plugin's
    /// text - as [`DETAIL`](crate::core_error_codes::DETAIL): it is shown as it is.
    #[must_use]
    pub fn detail(text: impl Into<String>) -> Self {
        let text = text.into();
        Self::new(crate::core_error_codes::DETAIL, text.clone()).with("detail", text)
    }

    /// The error with the parameter `name` set to `value`.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<String>) -> Self {
        self.params.insert(name.to_owned(), value.into());
        self
    }

    /// The `message` of a failed query (`onFailure`): the JSON object of the error.
    #[must_use]
    pub fn failure_message(&self) -> String {
        // A struct of strings always serializes; the English text is the fallback all the same.
        serde_json::to_string(self).unwrap_or_else(|_| self.message.clone())
    }

    /// The error a [`failure_message`](Self::failure_message) holds; `None` for a plain message.
    #[must_use]
    #[cfg(test)]
    pub fn from_failure_message(text: &str) -> Option<Self> {
        if !text.trim_start().starts_with('{') {
            return None;
        }
        serde_json::from_str::<Self>(text)
            .ok()
            .filter(|error| is_key(&error.code))
    }

    /// Sets the notification argument `name` to the English text and `<name>@code` to the coded
    /// form ([`CODED_ARG_SUFFIX`], [`coded_value`](Self::coded_value)).
    pub fn put_arg(&self, args: &mut BTreeMap<String, String>, name: &str) {
        args.insert(name.to_owned(), self.message.clone());
        args.insert(format!("{name}{CODED_ARG_SUFFIX}"), self.coded_value());
    }

    /// The two notice arguments of `arg`: the English text under its name and the coded form
    /// beside it - for the notice helpers that take `&[(&str, String)]`.
    #[must_use]
    pub fn notice_args(&self, arg: ErrorArg) -> [(&'static str, String); 2] {
        [
            (arg.name(), self.message.clone()),
            (arg.coded_name(), self.coded_value()),
        ]
    }

    /// The value of a `<name>@code` notification argument: `{"code", "params"}` as JSON.
    #[must_use]
    pub fn coded_value(&self) -> String {
        let coded = Coded {
            code: self.code.clone(),
            params: self.params.clone(),
        };
        // A struct of strings always serializes; without it the argument is plain.
        serde_json::to_string(&coded).unwrap_or_default()
    }
}

/// The error the notification argument `name` carries in coded form ([`CoreError::put_arg`]);
/// `None` for a plain argument.
#[must_use]
pub fn coded_arg(args: &BTreeMap<String, String>, name: &str) -> Option<CoreError> {
    let message = args.get(name)?;
    let coded: Coded =
        serde_json::from_str(args.get(&format!("{name}{CODED_ARG_SUFFIX}"))?).ok()?;
    is_key(&coded.code).then(|| CoreError {
        code: coded.code,
        params: coded.params,
        message: message.clone(),
    })
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CoreError {}

/// Whether `code` has the shape of an i18n key: dotted lower-case segments
/// (`errors.io.not_found`, `plugin.seo.fetch_failed`).
pub(crate) fn is_key(code: &str) -> bool {
    let mut parts = code.split('.');
    let first_ok = parts.next().is_some_and(|first| {
        first.starts_with(|c: char| c.is_ascii_lowercase())
            && first
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    });
    let mut rest = 0;
    let rest_ok = parts.all(|part| {
        rest += 1;
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    });
    first_ok && rest_ok && rest > 0
}

#[cfg(test)]
#[path = "core_error_tests.rs"]
mod tests;
