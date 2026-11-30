//! Basic auth for the host's own fetches (RB-099-30): the plugins' `http` capability
//! (`plugins::services::http`) - and with it the sitemap discovery of the bundled
//! `sitemap-capture` - goes out signed in where a view would be, so a check reads the page behind
//! the auth layer and not its `401`.
//!
//! The rules are the views' (`super::decide::eligible`), each held by a test: only a URL whose
//! exact origin (scheme, host, port) is the origin of an environment listed under
//! `basicAuth.environments`, only `https` or plain `http` on this machine ([`AuthOrigin`]), never
//! an address with user info, and only the credential stored for that origin in the open project.
//! Without one nothing is sent and nobody is asked. The header is the host's: a plugin can neither
//! set one (`crate::sitemap::http::outgoing`) nor read it, and the transport adds it only to a
//! request of the origin it was made for ([`Authorization::value_for`]); a redirect is answered,
//! never followed. The value never reaches a `Debug` output, and its token is registered with
//! `rb_diag`, so no log line can show it.

use std::fmt;

use base64::Engine as _;
use rb_config::ProjectConfig;

use super::decide::Eligible;
use super::origin::AuthOrigin;
use super::store::Credential;

/// The environment whose stored credential a host fetch of `url` carries: the one listed under
/// `basicAuth.environments` whose origin is exactly `url`'s; `None` for every other URL.
#[must_use]
pub fn fetch_target(url: &str, config: &ProjectConfig) -> Option<Eligible> {
    let origin = AuthOrigin::parse(url).ok()?;
    config
        .environments
        .iter()
        .filter(|environment| config.basic_auth.uses(&environment.id))
        .find(|environment| AuthOrigin::parse(&environment.url).as_ref() == Ok(&origin))
        .map(|environment| Eligible {
            environment: environment.id.clone(),
            origin,
        })
}

/// The `Authorization` header of a host fetch, bound to the origin it was made for. A secret:
/// its `Debug` names the origin only.
#[derive(Clone, PartialEq, Eq)]
pub struct Authorization {
    origin: AuthOrigin,
    value: String,
}

impl Authorization {
    /// `Basic <base64(user:password)>` (RFC 7617) of `credential` for `origin`; the token is
    /// registered with `rb_diag` before it exists anywhere else.
    #[must_use]
    pub fn basic(origin: AuthOrigin, credential: &Credential) -> Self {
        let token = base64::engine::general_purpose::STANDARD.encode(format!(
            "{}:{}",
            credential.user(),
            credential.password()
        ));
        rb_diag::register_secret(credential.password());
        rb_diag::register_secret(&token);
        Self {
            origin,
            value: format!("Basic {token}"),
        }
    }

    /// The origin the header belongs to.
    #[must_use]
    pub fn origin(&self) -> &AuthOrigin {
        &self.origin
    }

    /// The header's value for a request of `url`: only when `url`'s origin is exactly this one.
    #[must_use]
    pub fn value_for(&self, url: &str) -> Option<&str> {
        (AuthOrigin::parse(url).as_ref() == Ok(&self.origin)).then_some(self.value.as_str())
    }
}

impl fmt::Debug for Authorization {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Authorization")
            .field("origin", &self.origin.to_string())
            .field("value", &"<masked>")
            .finish()
    }
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
