//! The app's own writes of a trusted project's protected parts (RB-090-06): a request the API
//! client saves below `.rbrowser/api/`, a host the person allows, an asset origin the person
//! adds. Each changes the hash, so without this the project would ask again after every save.
//!
//! [`before_own_write`] notes the trusted form and the digest of every other kind of part;
//! [`after_own_write`] moves the person's decision to the new hash only when the project was
//! trusted, the decision is still the one noted, nothing of another kind changed and no link
//! leads out. A pull that lands beside the write and touches another kind is never covered;
//! the project asks again. What the app writes into the parts of the kinds it names is its own
//! responsibility: only a person's action may be wrapped this way, never an MCP caller's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{ProtectedKind, load_trust_store, state_and_kinds, update_trust_store};
use crate::ConfigError;

/// A trusted project's form before an own write ([`before_own_write`]).
#[derive(Clone, Debug)]
pub struct OwnWrite {
    root: PathBuf,
    hash: String,
    kinds: Vec<ProtectedKind>,
    others: BTreeMap<ProtectedKind, String>,
}

/// The digests of every kind but `kinds`.
fn others(
    by_kind: BTreeMap<ProtectedKind, String>,
    kinds: &[ProtectedKind],
) -> BTreeMap<ProtectedKind, String> {
    by_kind
        .into_iter()
        .filter(|(kind, _)| !kinds.contains(kind))
        .collect()
}

/// Before the app writes parts of `kinds` of the project at `root` for a person: the form to
/// hold the write to when the store at `store` trusts the project now, `None` when it does
/// not (then there is no decision to keep).
///
/// # Errors
///
/// The project files or the store cannot be read.
pub fn before_own_write(
    root: &Path,
    store: &Path,
    kinds: &[ProtectedKind],
) -> Result<Option<OwnWrite>, ConfigError> {
    let decisions = load_trust_store(store)?;
    let raw = crate::load::read_files(root)?;
    let (state, by_kind) = state_and_kinds(root, &raw, &decisions)?;
    if !state.trusted {
        return Ok(None);
    }
    Ok(Some(OwnWrite {
        root: root.to_path_buf(),
        hash: state.hash,
        kinds: kinds.to_vec(),
        others: others(by_kind, kinds),
    }))
}

/// After the write [`before_own_write`] noted: the decision of the store at `store` moves to the
/// project's new hash (keeping its time) when it is still the one noted, no part of another
/// kind changed and no link leads out of the project. Answers whether the project is trusted
/// now.
///
/// # Errors
///
/// The project files or the store cannot be read, or the store not written.
pub fn after_own_write(own: &OwnWrite, store: &Path) -> Result<bool, ConfigError> {
    let decisions = load_trust_store(store)?;
    let raw = crate::load::read_files(&own.root)?;
    let (state, by_kind) = state_and_kinds(&own.root, &raw, &decisions)?;
    if state.trusted {
        return Ok(true);
    }
    if !state.unpinned.is_empty() || others(by_kind, &own.kinds) != own.others {
        return Ok(false);
    }
    let mut moved = false;
    update_trust_store(store, |decisions| {
        let noted = decisions
            .record(&own.root)
            .filter(|record| record.hash == own.hash)
            .map(|record| record.decided_at.clone());
        if let Some(decided_at) = noted {
            decisions.grant(&own.root, &state.hash, &decided_at);
            moved = true;
        }
    })?;
    Ok(moved)
}

#[cfg(test)]
#[path = "own_write_tests.rs"]
mod tests;
