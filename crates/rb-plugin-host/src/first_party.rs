//! Which plugins are first-party (RB-100-17 part 2, RB-100-13): rights the application gives
//! by plugin id - the host actions, the settings under the id, a panel taken for a person in
//! front of it - belong to the plugin rBrowser ships, never to another package that takes its id.
//!
//! - A package with a first-party id ([`FirstParty::reserves`], `plugins/first-party.json` in the
//!   app) loads from the person's folder or the project only when it is signed with a release
//!   key (`sign::EMBEDDED_KEYS`); otherwise it is refused with `plugins.error.first_party_id`
//!   ([`FirstParty::admits`]). The bundle beside the executable is the installation itself and
//!   loads as before.
//! - A loaded package is first-party ([`FirstParty::is_first_party`]) when it is signed with a
//!   release key, wherever it lies, or when it is the bundle's own unsigned package - which only
//!   development mode loads, from the installation's folder.

use std::collections::BTreeSet;

use rb_plugin_types::{Failure, FailureKind, codes};

use crate::loader::PluginSource;
use crate::manifest::PluginManifest;
use crate::sign::{decode_public_key, key_fingerprint, root_keys};

/// The first-party plugins' ids and the fingerprints of the keys that sign them.
#[derive(Clone, Debug, Default)]
pub struct FirstParty {
    ids: BTreeSet<String>,
    keys: BTreeSet<String>,
}

impl FirstParty {
    /// `ids` signed by the keys of fingerprints `keys`.
    #[must_use]
    pub fn new(ids: BTreeSet<String>, keys: BTreeSet<String>) -> Self {
        Self { ids, keys }
    }

    /// `ids` signed by the release keys this build ships (the configured, unexpired roots).
    #[must_use]
    pub fn release(ids: BTreeSet<String>) -> Self {
        let keys = root_keys()
            .iter()
            .filter_map(|root| decode_public_key(root.public_key).ok())
            .map(|key| key_fingerprint(&key))
            .collect();
        Self { ids, keys }
    }

    /// Whether `id` is a first-party plugin's.
    #[must_use]
    pub fn reserves(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    /// Whether `fingerprint` is a release key's.
    #[must_use]
    pub fn is_release_key(&self, fingerprint: &str) -> bool {
        self.keys.contains(fingerprint)
    }

    /// Whether a verified package of `manifest` is signed with a release key: its manifest names
    /// one, and the verifier held the signature to the key the manifest names.
    fn release_signed(&self, manifest: &PluginManifest, signed: bool) -> bool {
        signed
            && decode_public_key(&manifest.public_key)
                .is_ok_and(|key| self.is_release_key(&key_fingerprint(&key)))
    }

    /// Whether a verified package from `source` may load: the bundle's always, from the person's
    /// folder or the project a first-party id only signed with a release key.
    #[must_use]
    pub fn admits(&self, source: PluginSource, manifest: &PluginManifest, signed: bool) -> bool {
        source == PluginSource::Bundled
            || !self.reserves(&manifest.id)
            || self.release_signed(manifest, signed)
    }

    /// Whether a loaded package from `source` is first-party: signed with a release key, or the
    /// bundle's own unsigned package (development mode).
    #[must_use]
    pub fn is_first_party(
        &self,
        source: PluginSource,
        manifest: &PluginManifest,
        signed: bool,
    ) -> bool {
        self.release_signed(manifest, signed) || (source == PluginSource::Bundled && !signed)
    }

    /// The refusal of a package with first-party id `id` that may not load.
    #[must_use]
    pub fn refusal(id: &str) -> Failure {
        Failure::coded(FailureKind::AccessDenied, codes::FIRST_PARTY_ID).with_param("id", id)
    }
}

#[cfg(test)]
#[path = "first_party_tests.rs"]
mod tests;
