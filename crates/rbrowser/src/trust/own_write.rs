//! The app's own writes of the open project's protected parts for a person (RB-090-06): a
//! request the API client's panel saves below `.rbrowser/api/`, a host the person allows in
//! the API client, the load test or the settings, an asset origin the person adds to an
//! environment. Each changes the trust hash; [`keep_through_own_write`] keeps the person's
//! decision through it (`rb_config::trust::before_own_write`), so the project does not ask
//! again for what the person just did. A write from MCP is never wrapped: it asks again.

use rb_config::trust::{HOST_GRANT_KEYS, ProtectedKind, after_own_write, before_own_write};

use crate::control::Core;

/// The kinds a person's settings write of `key` changes, and so keeps the trust through: a
/// host grant's key (or its plugin's whole object) its grant; the environments their asset
/// origins and, when the write renames one (`renames`), the API client's environment file
/// below `.rbrowser/api/` that follows the rename. Empty for every other key: that write asks
/// again when it changes a protected part.
#[must_use]
pub fn settings_kinds(key: &str, renames: bool) -> Vec<ProtectedKind> {
    let first = key.split(['.', '[', '/']).next().unwrap_or(key);
    if first == "environments" {
        let mut kinds = vec![ProtectedKind::AssetOrigins];
        if renames {
            kinds.push(ProtectedKind::ApiRequests);
        }
        return kinds;
    }
    let grant = HOST_GRANT_KEYS.iter().any(|grant| {
        *grant == key
            || grant
                .strip_prefix(key)
                .is_some_and(|rest| rest.starts_with('.'))
    });
    if grant {
        vec![ProtectedKind::HostGrants]
    } else {
        Vec::new()
    }
}

/// Runs `write`, a person's change of the open project's parts of `kinds`, and keeps the
/// person's trust decision through it when the project was trusted before and nothing else
/// changed meanwhile. No trust check runs from before the write to after the decision moved
/// (`super::state::one_check`), so none sees the project half written. When the decision
/// cannot be kept, the trust is checked again at once: the shell state and the project
/// plugins follow, the banner asks.
pub fn keep_through_own_write<R>(
    core: &Core,
    kinds: &[ProtectedKind],
    write: impl FnOnce() -> R,
) -> R {
    let (result, kept) = {
        let _no_check_between = super::state::one_check();
        let noted = core
            .host()
            .project_root()
            .zip(super::store_path(core))
            .map(|(root, store)| {
                before_own_write(&root, &store, kinds).map(|own| own.map(|own| (own, store)))
            });
        let result = write();
        let kept = match noted {
            // No project, or no store: nothing was trusted, nothing to keep.
            None | Some(Ok(None)) => Ok(true),
            Some(Ok(Some((own, store)))) => after_own_write(&own, &store),
            Some(Err(error)) => Err(error),
        };
        (result, kept)
    };
    match kept {
        // A check before the lock was taken may have left the shell state behind.
        Ok(true) if !core.host().shell_state().trusted => super::on_config_changed(core),
        Ok(true) => {}
        Ok(false) => {
            tracing::info!("other protected parts changed beside the own write; trust asks again");
            super::on_config_changed(core);
        }
        Err(error) => {
            tracing::warn!(%error, "the trust could not follow the own write; it asks again");
            super::on_config_changed(core);
        }
    }
    result
}

#[cfg(test)]
#[path = "own_write_tests.rs"]
mod tests;
