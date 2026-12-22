//! Where plugins come from and how a start loads them (`docs/plugins.md`, "Packages, signing and
//! trust"): the bundled first-party plugins, the ones a person installed, and the project's own
//! in `.rbrowser/plugins/` - **only under workspace trust**.
//!
//! New in rBrowser (rCommander loads from its installation folder alone). The order decides a
//! collision: bundled first, then user-installed, then project plugins, so a project can never
//! shadow a plugin the person relies on. Every package is verified again at every start; a
//! refusal is reported with its code and never stops the others.
//!
//! RB-091-04 (after rDownloader): the bundle is where first-party plugins come from, not what
//! every start loads - only the bundled plugins the person chose ([`Sources::chosen`]) load, the
//! others are [`LoadReport::available`], and a newer copy of the same key from the repository
//! stands in for its bundled package ([`crate::loader_choice`]).

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use rb_plugin_types::{Capability, Failure, FailureKind, PluginKind, codes, paths};

use crate::{
    commands::plugin_command_defs,
    first_party::FirstParty,
    health::PluginHealths,
    loader_choice::{Candidate, Declared, choose},
    manifest::PluginManifest,
    package::{PACKAGE_EXTENSION, VerifiedPackage},
    plugin::{LoadedPlugin, PluginOptions},
    refusal::refusal_failure,
    registry::Registry,
    sinks::{LocaleSink, SettingsSink, WorkspaceTrust},
    verifier::{PluginVerifier, VerifyError},
};

pub(crate) use crate::loader_declared::declared_manifest;
pub use crate::loader_declared::{declared_capabilities, declared_grants};

/// The most packages read from one folder.
const MAX_PACKAGES_PER_FOLDER: usize = 256;

/// Where a plugin came from.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginSource {
    /// Shipped beside `rbrowser.exe`, signed with rBrowser's key.
    Bundled,
    /// Installed by the person in Settings > Plugins.
    User,
    /// Checked in with the project, `.rbrowser/plugins/`.
    Project,
}

/// The folders a start reads.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    pub bundled: Option<PathBuf>,
    pub user: Option<PathBuf>,
    pub project_root: Option<PathBuf>,
    /// The bundled plugins the person chose (RB-091-04); `None` loads every bundled package.
    pub chosen: Option<BTreeSet<String>>,
    /// Manifests already read without verifying them, by path (`crate::bundle::declared_manifests`
    /// for the choice), so the load does not read them again.
    pub declared: BTreeMap<PathBuf, PluginManifest>,
}

/// `.rbrowser/plugins/` of the project at `root`.
#[must_use]
pub fn project_plugins_dir(root: &Path) -> PathBuf {
    root.join(paths::CONFIG_DIR).join("plugins")
}

/// One package that did not load, and why.
#[derive(Debug)]
pub struct Refused {
    pub source: PluginSource,
    pub path: PathBuf,
    pub failure: Failure,
    /// What the package's manifest says it may do, read without trusting it - for the trust
    /// prompt, which lists a project plugin's capabilities.
    pub capabilities: Vec<Capability>,
    /// `(key_id, fingerprint)` of a key a person may confirm (trust on first use).
    pub untrusted_key: Option<(String, String)>,
    /// Whether the package carries a signature, once it verified (`false`: unsigned, accepted
    /// in development mode); `None` when the verification itself refused it (RB-080-51).
    pub signed: Option<bool>,
    /// What the package's manifest says of itself, read once at the load **without verifying
    /// it**: text to show a person as unverified, never an identity and never for an agent.
    /// `None` when it does not read - and for a project package of an untrusted workspace,
    /// whose text is not taken at all (RB-080-51).
    pub claims: Option<Box<PluginManifest>>,
}

/// One plugin loaded and activated.
pub struct LoadedEntry {
    pub source: PluginSource,
    pub path: PathBuf,
    pub plugin: LoadedPlugin,
    /// Notices of the load, such as a default shortcut left unbound.
    pub notices: Vec<Failure>,
    /// Its `page/` and `panel/` members, for the page scripts and panels (RB-060-12).
    pub ui_files: Arc<BTreeMap<String, Vec<u8>>>,
    /// Whether the package is signed (`false`: unsigned, accepted in development mode).
    pub signed: bool,
    /// Whether it is first-party ([`FirstParty::is_first_party`], RB-100-13): signed with a
    /// release key, or the bundle's own unsigned package. Rights the application gives a plugin
    /// id - a panel taken for a person, the host actions - go to it alone.
    pub first_party: bool,
}

/// One verified package the person switched off (`plugins.disabled`): not loaded, but listed in
/// Settings > Plugins (RB-080-51).
#[derive(Clone, Debug)]
pub struct DisabledEntry {
    pub source: PluginSource,
    pub path: PathBuf,
    pub manifest: PluginManifest,
    /// As [`LoadedEntry::signed`].
    pub signed: bool,
}

/// A bundled package whose plugin the person did not choose (RB-091-04): not loaded, not
/// verified, offered by the first-run wizard and the catalogue. Its manifest is what the package
/// says of itself - text to show, never an identity; an install verifies it at the next start.
#[derive(Clone, Debug)]
pub struct AvailableEntry {
    pub path: PathBuf,
    pub manifest: PluginManifest,
}

/// What a start loaded and refused.
#[derive(Default)]
pub struct LoadReport {
    pub loaded: Vec<LoadedEntry>,
    pub refused: Vec<Refused>,
    /// The packages skipped for `plugins.disabled`.
    pub disabled: Vec<DisabledEntry>,
    /// The bundled packages not chosen (RB-091-04).
    pub available: Vec<AvailableEntry>,
}

/// What a load needs besides the folders.
pub struct LoadContext<'a> {
    pub verifier: &'a PluginVerifier,
    pub trust: &'a dyn WorkspaceTrust,
    pub locales: &'a dyn LocaleSink,
    pub settings: &'a dyn SettingsSink,
    /// The services and the project the plugins share; `settings` is replaced per plugin by
    /// [`SettingsSink::values`] and `health` by the plugin's own from [`LoadContext::healths`].
    pub options: PluginOptions,
    /// Every plugin's own health, by id (RB-090-59): never one shared by two plugins, whose
    /// failures, suspension and running calls would then be each other's.
    pub healths: &'a PluginHealths,
    /// The ids the person disabled (`plugins.disabled`); skipped, their settings kept.
    pub disabled: BTreeSet<String>,
    /// The first-party ids and release keys (RB-100-17): such an id loads from the person's
    /// folder or the project only signed with a release key.
    pub first_party: FirstParty,
}

/// The `.rbplugin` files of `sources`, in loading order.
#[must_use]
pub fn discover(sources: &Sources) -> Vec<(PluginSource, PathBuf)> {
    let project = sources.project_root.as_deref().map(project_plugins_dir);
    [
        (PluginSource::Bundled, sources.bundled.clone()),
        (PluginSource::User, sources.user.clone()),
        (PluginSource::Project, project),
    ]
    .into_iter()
    .filter_map(|(source, folder)| folder.map(|folder| (source, folder)))
    .flat_map(|(source, folder)| {
        packages_in(&folder)
            .into_iter()
            .map(move |path| (source, path))
    })
    .collect()
}

fn packages_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == PACKAGE_EXTENSION))
        .collect();
    found.sort();
    found.truncate(MAX_PACKAGES_PER_FOLDER);
    found
}

/// Verifies, admits, loads and activates every package of `sources`.
pub async fn load_all(
    sources: &Sources,
    context: &LoadContext<'_>,
    registry: &mut Registry,
) -> LoadReport {
    let mut report = LoadReport::default();
    let project_trusted = sources
        .project_root
        .as_deref()
        .is_some_and(|root| context.trust.is_trusted(root));
    // What the bundled and the person's packages say of themselves, for the choice (RB-091-04);
    // a project package is never read before its trust is known. The bundle's were read once
    // already for the choice (`Sources::declared`, review 8).
    let mut manifests: BTreeMap<PathBuf, PluginManifest> = BTreeMap::new();
    let candidates: Vec<Candidate> = discover(sources)
        .into_iter()
        .map(|(source, path)| {
            let declared = if source == PluginSource::Project {
                None
            } else {
                sources
                    .declared
                    .get(&path)
                    .cloned()
                    .or_else(|| declared_manifest(&path))
                    .map(|manifest| {
                        let declared = Declared::of(&manifest);
                        manifests.insert(path.clone(), manifest);
                        declared
                    })
            };
            Candidate {
                source,
                path,
                declared,
            }
        })
        .collect();
    let choice = choose(candidates, sources.chosen.as_ref());
    let mut left_out = choice.superseded;
    for path in choice.available {
        if let Some(manifest) = manifests.remove(&path) {
            report.available.push(AvailableEntry { path, manifest });
        }
    }
    for (source, path, fallbacks) in choice.load {
        if source == PluginSource::Project && !project_trusted {
            report.refused.push(Refused {
                source,
                capabilities: declared_capabilities(&path),
                path,
                failure: Failure::coded(FailureKind::AccessDenied, codes::UNTRUSTED_WORKSPACE),
                untrusted_key: None,
                signed: None,
                claims: None,
            });
            continue;
        }
        let unused =
            load_or_fall_back(&mut report, (source, path), fallbacks, context, registry).await;
        left_out.extend(unused);
    }
    for path in left_out {
        let version = manifests
            .get(&path)
            .map(|manifest| manifest.version.to_string())
            .unwrap_or_default();
        tracing::debug!(
            path = %path.display(),
            %version,
            "a plugin package left out for another copy"
        );
    }
    report
}

/// Loads `first`, or the first of its `fallbacks` that is not refused: the older versions of a
/// bundled package (RB-100-70) and the package a person's copy stands in for (RB-091-04,
/// review 2). Each is verified like any other; a refused one - tampered, broken, for a newer app -
/// is listed and the next one is tried. A copy that loads is first-party only when it is signed
/// (the declared key is the bundle's, the verifier held the signature to it); an unsigned
/// development copy of a first-party id is refused (`plugins.error.first_party_id`, RB-100-17).
/// Answers the fallbacks it did not need.
async fn load_or_fall_back(
    report: &mut LoadReport,
    first: (PluginSource, PathBuf),
    fallbacks: Vec<PathBuf>,
    context: &LoadContext<'_>,
    registry: &mut Registry,
) -> Vec<PathBuf> {
    let stands_in = !fallbacks.is_empty();
    let mut fallbacks = fallbacks.into_iter();
    let (mut source, mut path) = first;
    loop {
        let outcome = load_one(source, &path, context, registry).await;
        if outcome.is_err()
            && let Some(next) = fallbacks.next()
        {
            tracing::warn!(
                path = %path.display(),
                next = %next.display(),
                "a plugin package was refused; the bundled one behind it is tried"
            );
            record(report, source, path, outcome);
            (source, path) = (PluginSource::Bundled, next);
            continue;
        }
        let signed = match &outcome {
            Ok(Outcome::Loaded(loaded)) => loaded.3,
            Ok(Outcome::Disabled(_, signed)) => *signed,
            Err(_) => false,
        };
        let shown = if stands_in && signed {
            PluginSource::Bundled
        } else {
            source
        };
        record(report, shown, path, outcome);
        return fallbacks.collect();
    }
}

/// Adds what became of the package at `path` from `source` to `report`.
fn record(
    report: &mut LoadReport,
    source: PluginSource,
    path: PathBuf,
    outcome: Result<Outcome, LoadFailure>,
) {
    match outcome {
        Ok(Outcome::Loaded(loaded)) => {
            let (plugin, notices, ui_files, signed, first_party) = *loaded;
            report.loaded.push(LoadedEntry {
                source,
                path,
                plugin,
                notices,
                ui_files: Arc::new(ui_files),
                signed,
                first_party,
            });
        }
        Ok(Outcome::Disabled(manifest, signed)) => report.disabled.push(DisabledEntry {
            source,
            path,
            manifest: *manifest,
            signed,
        }),
        Err((failure, untrusted_key, signed)) => {
            let claims = declared_manifest(&path).map(Box::new);
            report.refused.push(Refused {
                source,
                capabilities: claims
                    .as_ref()
                    .map(|manifest| manifest.grants.granted.iter().copied().collect())
                    .unwrap_or_default(),
                path,
                failure,
                untrusted_key,
                signed,
                claims,
            });
        }
    }
}

/// The failure, the key a person may confirm, and whether the package is signed when it
/// verified.
type LoadFailure = (Failure, Option<(String, String)>, Option<bool>);
/// The plugin, its notices, its `page/` and `panel/` members, whether it is signed and whether it
/// is first-party.
type Loaded = (
    LoadedPlugin,
    Vec<Failure>,
    BTreeMap<String, Vec<u8>>,
    bool,
    bool,
);

/// What became of one verified package.
enum Outcome {
    Loaded(Box<Loaded>),
    /// Skipped for `plugins.disabled`: its manifest and whether it is signed.
    Disabled(Box<PluginManifest>, bool),
}

async fn load_one(
    source: PluginSource,
    path: &Path,
    context: &LoadContext<'_>,
    registry: &mut Registry,
) -> Result<Outcome, LoadFailure> {
    let first = &context.first_party;
    let package = context
        .verifier
        .verify_file(path)
        .map_err(|error| match error {
            // A first-party id under a key nobody trusts is refused for the id: no key to
            // confirm is offered for it (RB-100-17).
            VerifyError::UntrustedKey { id, .. }
                if source != PluginSource::Bundled && first.reserves(&id) =>
            {
                (FirstParty::refusal(&id), None, None)
            }
            VerifyError::UntrustedKey {
                key_id,
                fingerprint,
                ..
            } => (
                Failure::coded(FailureKind::AccessDenied, codes::KEY_UNTRUSTED)
                    .with_param("fingerprint", &fingerprint),
                Some((key_id, fingerprint)),
                None,
            ),
            VerifyError::Other(error) => (refusal_failure(&error), None, None),
        })?;
    let signed = package.signature.is_some();
    if !first.admits(source, &package.manifest, signed) {
        return Err((
            FirstParty::refusal(&package.manifest.id),
            None,
            Some(signed),
        ));
    }
    let first_party = first.is_first_party(source, &package.manifest, signed);
    if context.disabled.contains(&package.manifest.id) {
        return Ok(Outcome::Disabled(Box::new(package.manifest), signed));
    }
    registry
        .admit(&package.manifest)
        .map_err(|failure| (failure, None, Some(signed)))?;
    let loaded = activate(&package, context).await;
    if loaded.is_err() {
        registry.remove(&package.manifest.id);
        context.locales.unregister(&package.manifest.id);
    }
    loaded
        .map(|(plugin, notices)| {
            Outcome::Loaded(Box::new((
                plugin,
                notices,
                package.ui_files(),
                signed,
                first_party,
            )))
        })
        .map_err(|failure| (failure, None, Some(signed)))
}

async fn activate(
    package: &VerifiedPackage,
    context: &LoadContext<'_>,
) -> Result<(LoadedPlugin, Vec<Failure>), Failure> {
    // Each plugin reads its own settings and has its own health, never one another's.
    let options = PluginOptions {
        settings: context.settings.values(&package.manifest.id),
        health: context.healths.of(&package.manifest.id),
        ..context.options.clone()
    };
    let plugin = LoadedPlugin::load(package, options)?;
    let id = &package.manifest.id;
    for (language, bytes) in package.locales() {
        context
            .locales
            .register(id, language, bytes)
            .map_err(|reason| {
                Failure::coded(FailureKind::BadData, codes::INVALID).with_param("reason", reason)
            })?;
    }
    if let Some(schema) = package.settings_schema() {
        let schema = crate::contents::check_settings_schema(schema)
            .map_err(|error| refusal_failure(&error))?;
        context
            .settings
            .register_plugin_schema(id, &schema)
            .map_err(|reason| {
                Failure::coded(FailureKind::BadData, codes::INVALID).with_param("reason", reason)
            })?;
    }
    if package.manifest.is(PluginKind::Feature) {
        plugin.activate().await?;
    }
    let (_, notices) = plugin_command_defs(&package.manifest);
    Ok((plugin, notices))
}

#[cfg(test)]
#[path = "loader_tests.rs"]
mod tests;
