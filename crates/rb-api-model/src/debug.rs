//! `Debug` by hand for the types that carry secret values (RB-100-37): a secret never appears in
//! `Debug` output, so neither a log line nor a test failure shows it. [`Auth`] shows its kind and
//! what is no secret (user name, key name, URLs, client id), its password, token, key value and
//! client secret as [`MASK`]; a [`Resolved`] text is shown with its secrets masked; a secret
//! [`Value`] without its text.

use std::fmt;

use crate::mask::{MASK, mask};
use crate::request::Auth;
use crate::vars::{Resolved, Value};

/// A secret's text in `Debug` output: [`MASK`] when set, `""` when empty, so a missing password
/// is told from a set one.
struct Hidden<'a>(&'a str);

impl fmt::Debug for Hidden<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = if self.0.is_empty() { "" } else { MASK };
        fmt::Debug::fmt(shown, f)
    }
}

impl fmt::Debug for Auth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Basic { username, password } => f
                .debug_struct("Basic")
                .field("username", username)
                .field("password", &Hidden(password))
                .finish(),
            Self::Digest { username, password } => f
                .debug_struct("Digest")
                .field("username", username)
                .field("password", &Hidden(password))
                .finish(),
            Self::Bearer { token } => f
                .debug_struct("Bearer")
                .field("token", &Hidden(token))
                .finish(),
            Self::ApiKey { name, value, place } => f
                .debug_struct("ApiKey")
                .field("name", name)
                .field("value", &Hidden(value))
                .field("place", place)
                .finish(),
            Self::OAuth2 {
                grant,
                token_url,
                auth_url,
                client_id,
                client_secret,
                scope,
                redirect_uri,
            } => f
                .debug_struct("OAuth2")
                .field("grant", grant)
                .field("token_url", token_url)
                .field("auth_url", auth_url)
                .field("client_id", client_id)
                .field("client_secret", &Hidden(client_secret))
                .field("scope", scope)
                .field("redirect_uri", redirect_uri)
                .finish(),
        }
    }
}

impl fmt::Debug for Resolved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resolved")
            .field("text", &mask(&self.text, &self.secrets))
            .field(
                "secrets",
                &self.secrets.iter().map(|_| MASK).collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = f.debug_struct("Value");
        if self.secret {
            out.field("text", &Hidden(&self.text));
        } else {
            out.field("text", &self.text);
        }
        out.field("secret", &self.secret).finish()
    }
}

#[cfg(test)]
#[path = "debug_tests.rs"]
mod tests;
