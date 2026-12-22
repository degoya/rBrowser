//! What a package says of itself, read without verifying it: text to show and the loader's choice,
//! never trusted ([`crate::loader`] verifies every package it loads).

use std::path::Path;

use rb_plugin_types::Capability;

use crate::{manifest::PluginManifest, package::MANIFEST_MEMBER};

/// The capabilities a package's manifest declares, read without verifying it: shown (the trust
/// dialog lists a project plugin's), never granted. Empty when the package does not read.
#[must_use]
pub fn declared_capabilities(path: &Path) -> Vec<Capability> {
    declared_grants(path)
        .map(|grants| grants.granted.into_iter().collect())
        .unwrap_or_default()
}

/// The `[capabilities]` a package's manifest declares with their settings - CDP domains, globs,
/// sidecar methods, the HTTP rate - read without verifying it: shown in the trust dialog
/// (review finding M1 of Charge 6), never granted. `None` when the package does not read.
#[must_use]
pub fn declared_grants(path: &Path) -> Option<crate::manifest::Grants> {
    declared_manifest(path).map(|manifest| manifest.grants)
}

/// A package's manifest, read without verifying it
/// ([`crate::loader::Refused::claims`], the declared grants): shown, never trusted. `None` when the package does not read.
pub(crate) fn declared_manifest(path: &Path) -> Option<PluginManifest> {
    let read = || -> anyhow::Result<PluginManifest> {
        let file = std::fs::File::open(path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        let member = archive.by_name(MANIFEST_MEMBER)?;
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(
            &mut std::io::Read::take(member, crate::manifest::MAX_MANIFEST_BYTES as u64 + 1),
            &mut bytes,
        )?;
        crate::manifest::parse_manifest(&bytes)
    };
    read().ok()
}
