//! The app's own writes of the open project's protected parts for a person (RB-090-06): a
//! request the API client's panel saves below `.rbrowser/api/`, a host the person allows in
//! the API client, the load test or the settings, an asset origin the person adds to an
//! environment. Each changes the trust hash; [`keep_through_own_write`] keeps the person's
//! decision through it (`rb_config::trust::before_own_write`), so the project does not ask
//! again for what the person just did. A write from MCP is never wrapped: it asks again.
//!
//! A person's edit of `startUrl` or the environments in the settings window also records the
//! origins it brings as the project's own ([`keep_through_own_edit`], RB-100-16): the person
//! typed them. An origin that came another way - a pull - stays foreign until the person trusts
//! the project again.

use std::path::Path;

use rb_config::trust::{
    HOST_GRANT_KEYS, ProtectedKind, after_own_write, before_own_write, update_trust_store,
};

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

/// Whether a settings write of `key` names the project's own origins: `startUrl` or the
/// environments (RB-100-16).
#[must_use]
pub fn names_own_origins(key: &str) -> bool {
    let first = key.split(['.', '[', '/']).next().unwrap_or(key);
    first == "environments" || first == "startUrl"
}

/// A person's settings write of `key` in the settings window (never an MCP caller's): kept
/// through as [`keep_through_own_write`] for the kinds it changes ([`settings_kinds`]), and when
/// it names the own origins ([`names_own_origins`]) the origins it brings are recorded as the
/// project's own in a trusted project (RB-100-16). Any other key is just written.
pub fn keep_through_own_edit<R>(
    core: &Core,
    key: &str,
    renames: bool,
    write: impl FnOnce() -> R,
) -> R {
    let kinds = settings_kinds(key, renames);
    let origins = names_own_origins(key);
    if kinds.is_empty() && !origins {
        return write();
    }
    keep_through(core, &kinds, origins, write)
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
    keep_through(core, kinds, false, write)
}

/// [`keep_through_own_write`]; with `origins`, the own origins the write brings are recorded too.
fn keep_through<R>(
    core: &Core,
    kinds: &[ProtectedKind],
    origins: bool,
    write: impl FnOnce() -> R,
) -> R {
    let (result, kept, recorded) = {
        let _no_check_between = super::state::one_check();
        let place = core.host().project_root().zip(super::store_path(core));
        let noted = place
            .as_ref()
            .map(|(root, store)| before_own_write(root, store, kinds));
        let was_trusted = matches!(noted, Some(Ok(Some(_))));
        let before = place
            .as_ref()
            .filter(|_| origins && was_trusted)
            .and_then(|(root, _)| file_origins(root));
        let result = write();
        let kept = match noted {
            // No project, or no store: nothing was trusted, nothing to keep.
            None | Some(Ok(None)) => Ok(true),
            Some(Ok(Some(own))) => place
                .as_ref()
                .map_or(Ok(true), |(_, store)| after_own_write(&own, store)),
            Some(Err(error)) => Err(error),
        };
        let recorded = match (&kept, before, &place) {
            (Ok(true), Some(before), Some((root, store))) => {
                record_new_origins(root, store, &before)
            }
            _ => false,
        };
        (result, kept, recorded)
    };
    // The plugins' local origins follow at once: the watcher may have applied the written
    // config during the write already, and then no reload comes after it (RB-100-16).
    if recorded {
        crate::plugins::services::shared().project_changed(core);
    }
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

/// The own origins of the project at `root` as its files say now; `None` when they do not load.
fn file_origins(root: &Path) -> Option<Vec<String>> {
    let loaded = rb_config::trust::load_project_with_trust(root, true).ok()?;
    Some(crate::plugins::services::origin_texts(
        &crate::plugins::services::project_origins(&loaded.config),
    ))
}

/// After a person's edit of the own origins: the trust record of `root` in the store at `store`
/// takes the origins the edit brought (`before` the edit's) and drops those it removed. Answers
/// whether the record changed.
fn record_new_origins(root: &Path, store: &Path, before: &[String]) -> bool {
    let Some(after) = file_origins(root) else {
        return false;
    };
    if after == before {
        return false;
    }
    let mut changed = false;
    let followed = update_trust_store(store, |decisions| {
        changed = decisions.follow_own_edit(root, before, &after);
    });
    match followed {
        Ok(_) => {
            tracing::info!("the person's edit of the project's own origins was recorded");
            changed
        }
        Err(error) => {
            tracing::warn!(%error, "the edited own origins were not recorded");
            false
        }
    }
}

#[cfg(test)]
#[path = "own_write_tests.rs"]
mod tests;
