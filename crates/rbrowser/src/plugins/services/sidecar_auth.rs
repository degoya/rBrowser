//! Basic auth for the Lighthouse browser (RB-100-09): Lighthouse measures in a headless browser
//! of the sidecar's own, which has no credentials, so a page behind Basic auth ended in
//! `net::ERR_INVALID_AUTH_CREDENTIALS`. The host hands the browser the stored credential of the
//! page's exact origin, by the rules of its own fetches (RB-099-30,
//! `crate::basic_auth::fetch`): only for a method of [`SIGNED_METHODS`], only when the `url` the
//! call names has the exact origin (scheme, host, port) of an environment behind Basic auth, only
//! `https` or plain `http` on this machine, never an address with user info, only the open
//! project's credential, and nobody is asked when none is stored.
//!
//! The credential goes under [`BASIC_AUTH_KEY`], which the host owns: whatever a plugin put there
//! is removed from every call first, so a plugin can neither forge one nor - since the sidecar
//! answers with a job id only - read one. The sidecar answers a server's challenge of that origin
//! alone (`sidecar/src/modules/lighthouse/auth.ts`); the password is registered with `rb_diag` and
//! never reaches a `Debug` output.

use std::sync::Arc;
use std::time::Duration;

use rb_plugin_types::{Failure, FailureKind, codes};
use serde_json::Value;

use crate::basic_auth::fetch::OriginCredential;
use crate::control::Core;

/// The key of a sidecar call's parameters that carries the host's credential.
pub const BASIC_AUTH_KEY: &str = "$basicAuth";

/// The sidecar methods whose `url` may carry a credential: a fixed list.
pub const SIGNED_METHODS: &[&str] = &["lighthouse.start"];

/// A plugin's sidecar `params` with [`BASIC_AUTH_KEY`] the host's: removed whatever the plugin
/// put there, then - for a method of [`SIGNED_METHODS`] whose `url` is a string - set to what
/// `lookup` finds for that URL. `lookup` is asked for nothing else; parameters that are no object
/// pass unchanged.
#[must_use]
pub fn with_basic_auth(
    mut params: Value,
    method: &str,
    lookup: impl FnOnce(&str) -> Option<OriginCredential>,
) -> Value {
    let Value::Object(map) = &mut params else {
        return params;
    };
    map.remove(BASIC_AUTH_KEY);
    if !SIGNED_METHODS.contains(&method) {
        return params;
    }
    let Some(url) = map.get("url").and_then(Value::as_str) else {
        return params;
    };
    if let Some(credential) = lookup(url) {
        map.insert(BASIC_AUTH_KEY.to_owned(), credential.to_params());
    }
    params
}

/// [`with_basic_auth`] over the credential stored in `core`'s open project. The lookup reads the
/// platform's credential store, which may ask the person to unlock it first (RB-099-05), so it
/// runs on a blocking thread; a call of any other method reads nothing.
///
/// # Errors
///
/// `plugins.error.host_failed` when the blocking thread ended without an answer.
pub async fn sign(core: Option<Arc<Core>>, method: &str, params: Value) -> Result<Value, Failure> {
    if !SIGNED_METHODS.contains(&method) {
        return Ok(with_basic_auth(params, method, |_| None));
    }
    let method = method.to_owned();
    tokio::task::spawn_blocking(move || {
        with_basic_auth(params, &method, |url| {
            core.and_then(|core| stored_for(&core, url))
        })
    })
    .await
    .map_err(|_| Failure::coded(FailureKind::Other, codes::HOST_FAILED))
}

/// The credential stored for the environment whose exact origin `url` has, in `core`'s project.
fn stored_for(core: &Core, url: &str) -> Option<OriginCredential> {
    let host = core.host();
    let project = host
        .project_root()
        .map(|root| crate::instance::file::key(&root));
    crate::basic_auth::service().for_sidecar(url, project.as_deref(), &host.config())
}

/// [`sign`] within `timeout`, the plugin call's own: reading the credential store may wait for
/// the person to unlock it, and the call ends at its time all the same.
///
/// # Errors
///
/// `plugins.error.host_failed` with the reason `timeout`, or [`sign`]'s.
pub async fn sign_within(
    core: Option<Arc<Core>>,
    method: &str,
    params: Value,
    timeout: Duration,
) -> Result<Value, Failure> {
    tokio::time::timeout(timeout, sign(core, method, params))
        .await
        .map_err(|_| {
            Failure::coded(FailureKind::Other, codes::HOST_FAILED).with_param("reason", "timeout")
        })?
}

#[cfg(test)]
#[path = "sidecar_auth_tests.rs"]
mod tests;
