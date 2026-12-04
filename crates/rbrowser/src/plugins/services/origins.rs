//! The open project's own origins (review finding L2 of Charge 6, RB-100-16): the origins of
//! its `startUrl` and environments that a plugin's `http` may reach on a non-public address and
//! the load test may send to without asking. Only a trusted project has any, and only those its
//! trust decision recorded (`rb_config::trust::TrustRecord::origins`): the URLs are not in the
//! trust hash, so an environment a pull points at another host later is not an own one until the
//! person trusts again.

use super::net::Origin;
use crate::control::Core;

/// The origins of the project's `startUrl` and environments.
#[must_use]
pub fn project_origins(config: &rb_config::ProjectConfig) -> Vec<Origin> {
    config
        .start_url
        .iter()
        .chain(
            config
                .environments
                .iter()
                .map(|environment| &environment.url),
        )
        .filter_map(|url| Origin::of(url))
        .collect()
}

/// The origins a plugin may fetch on a non-public address: the project's own
/// ([`project_origins`]) that its trust decision `recorded`, once the workspace is trusted; none
/// before - an untrusted project's config could name any local service (review finding L2 of
/// Charge 6) - and none the decision did not see (RB-100-16). Each once.
#[must_use]
pub fn local_origins(
    config: &rb_config::ProjectConfig,
    trusted: bool,
    recorded: &[String],
) -> Vec<Origin> {
    if !trusted {
        return Vec::new();
    }
    let recorded: Vec<Origin> = recorded
        .iter()
        .filter_map(|text| Origin::of(text))
        .collect();
    let mut own: Vec<Origin> = Vec::new();
    for origin in project_origins(config) {
        if recorded.contains(&origin) && !own.contains(&origin) {
            own.push(origin);
        }
    }
    own
}

/// `origins` in the form a trust decision records them (`scheme://host:port`), sorted, each
/// once.
#[must_use]
pub fn origin_texts(origins: &[Origin]) -> Vec<String> {
    let mut texts: Vec<String> = origins.iter().map(ToString::to_string).collect();
    texts.sort();
    texts.dedup();
    texts
}

/// The open project's own origins now ([`local_origins`]): its config in effect, its trust and
/// the origins its decision recorded.
#[must_use]
pub fn own_origins(core: &Core) -> Vec<Origin> {
    let host = core.host();
    if !host.shell_state().trusted {
        return Vec::new();
    }
    local_origins(&host.config(), true, &crate::trust::recorded_origins(core))
}

#[cfg(test)]
#[path = "origins_tests.rs"]
mod tests;
