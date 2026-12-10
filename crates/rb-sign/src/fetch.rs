//! What both fetchers of signed documents share: the user agent, the https-only client rules and
//! the bounded read of a body.
//!
//! The self-update (`rb_update::fetch`) and the plugin catalogue (`rb-plugin-host`'s
//! `repository_fetch.rs`) keep fetchers of their own - their contracts differ (a `404` is "nothing
//! published" for the one and an error for the other, only the update streams a download, the
//! timeouts differ) - but the rules a hostile server meets are these, once (RB-100-38): https at
//! the first address and at every redirect, at most [`MAX_REDIRECTS`], a status never turned into
//! an error by the client, a request that names nothing of the installation but `rBrowser/<version>`,
//! and a body refused above the caller's limit before and while it is read.

use std::io::Read;
use std::time::Duration;

use ureq::config::ConfigBuilder;
use ureq::typestate::AgentScope;

/// Most redirects one request follows; a GitHub release asset takes two.
pub const MAX_REDIRECTS: u32 = 5;

/// `rBrowser/<version>`, all a request says about this installation.
#[must_use]
pub fn user_agent() -> String {
    format!("rBrowser/{}", env!("CARGO_PKG_VERSION"))
}

/// The client rules every fetcher starts from: https at every hop, at most [`MAX_REDIRECTS`],
/// `connect` to connect, `idle` without a byte per read, the status left to the caller, the user
/// agent. A caller adds its own budget for a whole body or a whole request.
#[must_use]
pub fn https_config(connect: Duration, idle: Duration) -> ConfigBuilder<AgentScope> {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(MAX_REDIRECTS)
        .timeout_connect(Some(connect))
        .timeout_per_read(Some(idle))
        .http_status_as_error(false)
        .user_agent(user_agent())
}

/// Why a body was not read whole.
#[derive(Debug, thiserror::Error)]
pub enum BodyError {
    /// Declared or sent above the caller's limit.
    #[error("the body is larger than the limit")]
    TooLarge,
    /// The connection failed while reading.
    #[error(transparent)]
    Read(#[from] std::io::Error),
}

/// Reads a body of at most `limit` bytes: refused before a byte is read when the server declared
/// more (`declared`, its `Content-Length`), and while reading when it sends more than it declared.
///
/// # Errors
///
/// [`BodyError::TooLarge`] above the limit, [`BodyError::Read`] when reading fails.
pub fn read_bounded(
    declared: Option<u64>,
    reader: impl Read,
    limit: u64,
) -> Result<Vec<u8>, BodyError> {
    if declared.is_some_and(|length| length > limit) {
        return Err(BodyError::TooLarge);
    }
    let mut body = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut body)?;
    if u64::try_from(body.len()).unwrap_or(u64::MAX) > limit {
        return Err(BodyError::TooLarge);
    }
    Ok(body)
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
