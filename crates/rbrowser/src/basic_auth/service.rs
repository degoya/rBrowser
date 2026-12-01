//! The one Basic auth service of the process: the credential store, the answers given, and the
//! three things done with them - answer a challenge (CEF's IO thread), set and remove a
//! credential (`environment.auth`). A password is registered with `rb_diag` the moment it enters
//! the process, so no log line or diagnostics ZIP can show it; the errors name environments and
//! origins only.

use std::sync::{Mutex, OnceLock};

use rb_config::ProjectConfig;

use super::attempts::Attempts;
use super::decide::{Challenge, Eligible, Refusal, eligible, environment_origin, shown_origin};
use super::fetch::{Authorization, OriginCredential, fetch_target};
use super::origin::{AuthOrigin, OriginError};
use super::store::{Credential, CredentialStore, StoreError, platform_store, target_name};

/// Why a credential was not set or removed. Never carries a value.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AuthError {
    /// No environment has this id.
    #[error("there is no environment {0:?}")]
    UnknownEnvironment(String),
    /// The environment's URL may not carry a credential.
    #[error("the environment's address may not carry Basic auth: {0}")]
    Origin(OriginError),
    /// The credential store failed.
    #[error("{0}")]
    Store(StoreError),
    /// No project is open.
    #[error("open a project first")]
    NoProject,
}

/// The store and the answers given.
pub struct BasicAuth {
    store: Box<dyn CredentialStore>,
    attempts: Mutex<Attempts>,
}

static SERVICE: OnceLock<BasicAuth> = OnceLock::new();

/// The process's service over the platform's store.
pub fn service() -> &'static BasicAuth {
    SERVICE.get_or_init(|| BasicAuth::new(platform_store()))
}

impl BasicAuth {
    /// A service over `store`.
    #[must_use]
    pub fn new(store: Box<dyn CredentialStore>) -> Self {
        Self {
            store,
            attempts: Mutex::new(Attempts::default()),
        }
    }

    /// The credential that answers `challenge` in the view with browser id `browser` of the
    /// project with key `project` and config `config`. Every decision is logged at INFO - the
    /// environment, the origin, the realm and the reason, never the user, the password or the
    /// request's path (RB-099-04).
    ///
    /// # Errors
    ///
    /// The [`Refusal`]: the challenge is not answered.
    pub fn answer(
        &self,
        challenge: &Challenge<'_>,
        browser: i32,
        project: Option<&str>,
        config: &ProjectConfig,
    ) -> Result<Credential, Refusal> {
        let found = eligible(challenge, config);
        let environment = found.as_ref().ok().map(|found| found.environment.clone());
        let outcome = found.and_then(|found| self.stored(challenge, browser, project, &found));
        log_decision(
            challenge,
            browser,
            environment.as_deref(),
            outcome.as_ref().err(),
        );
        outcome
    }

    /// The credential stored for `found` in `project`, once per view, origin and realm.
    fn stored(
        &self,
        challenge: &Challenge<'_>,
        browser: i32,
        project: Option<&str>,
        found: &Eligible,
    ) -> Result<Credential, Refusal> {
        let project = project.ok_or(Refusal::NoProject)?;
        let credential = self
            .store
            .read(&target_name(project, &found.origin))
            .map_err(|error| {
                tracing::warn!(%error, "the Basic auth credential could not be read");
                Refusal::NoCredential
            })?
            .ok_or(Refusal::NoCredential)?;
        rb_diag::register_secret(credential.password());
        if !rb_util::lock(&self.attempts).take(browser, &found.origin, challenge.realm) {
            return Err(Refusal::Refused);
        }
        Ok(credential)
    }

    /// The `Authorization` a host fetch of `url` carries in the project with key `project` and
    /// config `config` (RB-099-30, [`super::fetch`]): the credential stored for the environment
    /// whose exact origin `url` has, else `None` - nobody is asked, and nothing is counted (a
    /// fetch is no view; a refused credential ends in the server's `401`, which the plugin
    /// reports). Logged at DEBUG with the environment and origin only.
    #[must_use]
    pub fn for_fetch(
        &self,
        url: &str,
        project: Option<&str>,
        config: &ProjectConfig,
    ) -> Option<Authorization> {
        let (found, credential) = self.for_origin_of(url, project, config)?;
        tracing::debug!(
            environment = %found.environment,
            origin = %found.origin,
            "Basic auth: a host fetch carries the stored credential"
        );
        Some(Authorization::basic(found.origin, &credential))
    }

    /// The credential the Lighthouse browser of the sidecar answers a challenge of `url`'s origin
    /// with (RB-100-09, `crate::plugins::services::sidecar_auth`): by the rules of
    /// [`Self::for_fetch`] - the environment whose exact origin `url` has, the open project, a
    /// stored credential, nobody asked. Logged at DEBUG with the environment and origin only.
    #[must_use]
    pub fn for_sidecar(
        &self,
        url: &str,
        project: Option<&str>,
        config: &ProjectConfig,
    ) -> Option<OriginCredential> {
        let (found, credential) = self.for_origin_of(url, project, config)?;
        tracing::debug!(
            environment = %found.environment,
            origin = %found.origin,
            "Basic auth: the Lighthouse browser carries the stored credential"
        );
        Some(OriginCredential::new(found.origin, credential))
    }

    /// The environment whose exact origin `url` has ([`fetch_target`]) and the credential stored
    /// for it in `project`; its password registered with `rb_diag`.
    fn for_origin_of(
        &self,
        url: &str,
        project: Option<&str>,
        config: &ProjectConfig,
    ) -> Option<(Eligible, Credential)> {
        let found = fetch_target(url, config)?;
        let project = project?;
        let credential = self
            .store
            .read(&target_name(project, &found.origin))
            .inspect_err(|error| {
                tracing::warn!(%error, "the Basic auth credential could not be read");
            })
            .ok()??;
        rb_diag::register_secret(credential.password());
        Some((found, credential))
    }

    /// Stores `credential` for the environment `id` of `config` in the project `project`;
    /// answers the origin it is bound to.
    ///
    /// # Errors
    ///
    /// [`AuthError`]: an unknown environment, an address that may not carry it, the store.
    pub fn set(
        &self,
        project: &str,
        config: &ProjectConfig,
        id: &str,
        credential: &Credential,
    ) -> Result<AuthOrigin, AuthError> {
        rb_diag::register_secret(credential.password());
        let origin = origin_of(config, id)?;
        self.store
            .write(&target_name(project, &origin), credential)
            .map_err(AuthError::Store)?;
        rb_util::lock(&self.attempts).reset();
        super::ask::asking().reset();
        Ok(origin)
    }

    /// Removes the credential of the environment `id`; `false` when there was none.
    ///
    /// # Errors
    ///
    /// [`AuthError`]: an unknown environment, an address that may not carry one, the store.
    pub fn remove(
        &self,
        project: &str,
        config: &ProjectConfig,
        id: &str,
    ) -> Result<bool, AuthError> {
        let origin = origin_of(config, id)?;
        let removed = self
            .store
            .remove(&target_name(project, &origin))
            .map_err(AuthError::Store)?;
        rb_util::lock(&self.attempts).reset();
        super::ask::asking().reset();
        Ok(removed)
    }

    /// Per environment of `config`, in its order, whether a credential is stored for its address
    /// in the project `project`, and its user - never the password (RB-094-29). Without a
    /// project, for an address that may not carry one, or when the store cannot be read: none.
    #[must_use]
    pub fn statuses(
        &self,
        project: Option<&str>,
        config: &ProjectConfig,
    ) -> Vec<rb_ipc::EnvironmentAuthStatus> {
        config
            .environments
            .iter()
            .map(|environment| {
                let user =
                    project.and_then(|project| self.stored_user(project, config, &environment.id));
                match user {
                    Some(user) => rb_ipc::EnvironmentAuthStatus::stored(&environment.id, &user),
                    None => rb_ipc::EnvironmentAuthStatus::none(&environment.id),
                }
            })
            .collect()
    }

    /// The user of the credential stored for the environment `id`; the password read with it is
    /// registered with `rb_diag` and dropped.
    fn stored_user(&self, project: &str, config: &ProjectConfig, id: &str) -> Option<String> {
        let origin = origin_of(config, id).ok()?;
        let credential = self
            .store
            .read(&target_name(project, &origin))
            .inspect_err(|error| {
                tracing::warn!(%error, "the Basic auth credential could not be read");
            })
            .ok()??;
        rb_diag::register_secret(credential.password());
        Some(credential.user().to_owned())
    }
}

/// One INFO line per challenge: answered, or why not. The origin is the challenge's scheme, host
/// and port (a proxy's host and port), never the request URL CEF passes along, whose path or
/// query may carry a token; the server's realm is quoted, so it cannot start a line of its own.
fn log_decision(
    challenge: &Challenge<'_>,
    browser: i32,
    environment: Option<&str>,
    refusal: Option<&Refusal>,
) {
    let origin = shown_origin(challenge);
    let origin = if challenge.is_proxy {
        format!("proxy {origin}")
    } else {
        origin
    };
    let environment = environment.unwrap_or("none");
    let realm = challenge.realm;
    match refusal {
        None => tracing::info!(
            browser,
            environment,
            origin = ?origin,
            realm = ?realm,
            "Basic auth: the stored credential answers the challenge"
        ),
        Some(refusal) => tracing::info!(
            browser,
            environment,
            origin = ?origin,
            realm = ?realm,
            reason = %refusal,
            "Basic auth: the challenge is not answered"
        ),
    }
}

fn origin_of(config: &ProjectConfig, id: &str) -> Result<AuthOrigin, AuthError> {
    environment_origin(config, id)
        .ok_or_else(|| AuthError::UnknownEnvironment(id.to_owned()))?
        .map_err(AuthError::Origin)
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
