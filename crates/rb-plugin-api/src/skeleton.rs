//! The skeleton every first-party plugin's `lib.rs` carried a copy of (RB-100-44), once: the
//! answer keys the host reads, a plugin's i18n key, the failures of an unknown contribution and of
//! arguments that do not read, and a JSON answer as text.
//!
//! [`key`] and [`bad_args`] take the plugin's id; [`plugin_skeleton!`](crate::plugin_skeleton)
//! binds both to it, so a plugin calls `key("errors.x")` and `bad_args(reason)` as before.

use std::fmt::Display;

use rb_util::text::cut;

use crate::{Failure, FailureKind, codes};

/// The answer key asking the host to show a panel of the plugin.
pub const OPEN_KEY: &str = "$open";
/// The answer key carrying posts to the plugin's page scripts and panels.
pub const POST_KEY: &str = "$post";

/// The most characters of a contribution's name [`unknown`] repeats.
pub const MAX_NAME_CHARS: usize = 64;
/// The most characters of the reason [`bad_args`] carries.
pub const MAX_REASON_CHARS: usize = 200;

/// The i18n key `plugin.<plugin>.<name>`.
#[must_use]
pub fn key(plugin: &str, name: &str) -> String {
    format!("plugin.{plugin}.{name}")
}

/// `plugins.error.unknown_contribution` for a command or tool the plugin does not have; the name
/// is cut to [`MAX_NAME_CHARS`], since it is the caller's text.
#[must_use]
pub fn unknown(name: &str) -> Failure {
    Failure::coded(FailureKind::NotFound, codes::UNKNOWN_CONTRIBUTION)
        .with_param("name", cut(name, MAX_NAME_CHARS))
}

/// `plugin.<plugin>.errors.bad_args` naming what does not read, cut to [`MAX_REASON_CHARS`].
#[must_use]
pub fn bad_args(plugin: &str, reason: impl Display) -> Failure {
    Failure::coded(FailureKind::BadData, &key(plugin, "errors.bad_args"))
        .with_param("reason", cut(&reason.to_string(), MAX_REASON_CHARS))
}

/// A tool's or command's JSON answer as the text the contract carries.
///
/// # Errors
///
/// The failure `value` carries.
pub fn answer<T: Display>(value: Result<T, Failure>) -> Result<String, Failure> {
    value.map(|value| value.to_string())
}

/// Binds [`key`] and [`bad_args`] to a plugin's id: `plugin_skeleton!(PLUGIN_ID);` in the
/// plugin's `lib.rs` defines `pub fn key(name)` and `pub fn bad_args(reason)` there.
#[macro_export]
macro_rules! plugin_skeleton {
    ($id:expr) => {
        /// The i18n key `plugin.<the plugin's id>.<name>`.
        #[must_use]
        pub fn key(name: &str) -> String {
            $crate::skeleton::key($id, name)
        }

        /// `plugin.<the plugin's id>.errors.bad_args` naming what does not read.
        #[must_use]
        pub fn bad_args(reason: impl ::std::fmt::Display) -> $crate::Failure {
            $crate::skeleton::bad_args($id, reason)
        }
    };
}

#[cfg(test)]
#[path = "skeleton_tests.rs"]
mod tests;
