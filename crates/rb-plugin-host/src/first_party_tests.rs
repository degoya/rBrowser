//! RB-100-17 (part 2) and RB-100-13: a first-party plugin's id loads from the person's folder or
//! the project only signed with the release key, and only a package signed with it - or the
//! bundle's own unsigned package in development mode - counts as first-party.

use std::{collections::BTreeSet, path::Path};

use ed25519_dalek::SigningKey;
use rb_plugin_types::codes;

use super::FirstParty;
use crate::loader::{
    LoadContext, LoadReport, PluginSource, Sources, load_all, project_plugins_dir,
};
use crate::sinks::{NoLocales, NoSettings, WorkspaceTrust};
use crate::test_support::{KEY_ID, ManifestBuilder, signing_key};
use crate::testbed::Bed;
use crate::{PluginHealths, PluginOptions, PluginVerifier, Registry, key_fingerprint};

static HEALTHS: std::sync::LazyLock<PluginHealths> =
    std::sync::LazyLock::new(PluginHealths::default);

struct TrustEverything;

impl WorkspaceTrust for TrustEverything {
    fn is_trusted(&self, _project_root: &Path) -> bool {
        true
    }
}

/// The first-party ids of these tests.
const API_CLIENT: &str = "api-client";

/// The release key of these tests.
fn release() -> SigningKey {
    signing_key(7)
}

/// Another publisher's key.
fn other() -> SigningKey {
    signing_key(1)
}

fn first_party() -> FirstParty {
    FirstParty::new(
        BTreeSet::from([API_CLIENT.to_owned(), "form-autofill".to_owned()]),
        BTreeSet::from([key_fingerprint(&release().verifying_key())]),
    )
}

/// A verifier trusting `key` under the tests' key id; unsigned packages in `development` mode.
fn verifier(key: &SigningKey, development: bool) -> PluginVerifier {
    let verifier = PluginVerifier::new(development);
    verifier
        .trust_key(KEY_ID.to_owned(), key.verifying_key())
        .expect("trust");
    verifier
}

/// Writes plugin `id` signed by `key` (or unsigned) into `folder`.
fn put(folder: &Path, id: &str, key: &SigningKey, signed: bool) {
    std::fs::create_dir_all(folder).expect("folder");
    let builder = ManifestBuilder::named(id, &id.replace('-', ""));
    let package = builder.package(&Bed::feature().build(), key, signed, &[]);
    std::fs::write(folder.join(format!("{id}.rbplugin")), package).expect("write");
}

async fn load(sources: &Sources, verifier: &PluginVerifier) -> LoadReport {
    let context = LoadContext {
        verifier,
        trust: &TrustEverything,
        locales: &NoLocales,
        settings: &NoSettings,
        options: PluginOptions::default(),
        healths: &HEALTHS,
        disabled: BTreeSet::new(),
        first_party: first_party(),
    };
    load_all(sources, &context, &mut Registry::new()).await
}

fn refused_codes(report: &LoadReport) -> Vec<(PluginSource, Option<&str>)> {
    report
        .refused
        .iter()
        .map(|refused| (refused.source, refused.failure.code()))
        .collect()
}

#[tokio::test]
async fn a_project_plugin_with_a_first_party_id_under_another_key_is_refused() {
    let project = tempfile::tempdir().expect("tempdir");
    put(
        &project_plugins_dir(project.path()),
        API_CLIENT,
        &other(),
        true,
    );
    put(
        &project_plugins_dir(project.path()),
        "form-autofill",
        &other(),
        true,
    );
    let sources = Sources {
        project_root: Some(project.path().to_path_buf()),
        ..Sources::default()
    };
    let report = load(&sources, &verifier(&other(), false)).await;
    assert!(report.loaded.is_empty(), "nothing of it loads");
    assert_eq!(
        refused_codes(&report),
        [
            (PluginSource::Project, Some(codes::FIRST_PARTY_ID)),
            (PluginSource::Project, Some(codes::FIRST_PARTY_ID)),
        ]
    );
    assert!(
        report
            .refused
            .iter()
            .all(|refused| refused.untrusted_key.is_none()),
        "no key to confirm is offered for it"
    );
}

#[tokio::test]
async fn a_hand_installed_first_party_id_is_refused_also_when_its_key_is_not_trusted_yet() {
    let user = tempfile::tempdir().expect("tempdir");
    put(user.path(), API_CLIENT, &other(), true);
    let sources = Sources {
        user: Some(user.path().to_path_buf()),
        ..Sources::default()
    };
    // Trusted: refused for the id.
    let report = load(&sources, &verifier(&other(), false)).await;
    assert!(report.loaded.is_empty());
    assert_eq!(
        refused_codes(&report),
        [(PluginSource::User, Some(codes::FIRST_PARTY_ID))]
    );
    // Not trusted yet: refused for the id as well, never offered as a key to confirm.
    let report = load(&sources, &PluginVerifier::new(false)).await;
    assert_eq!(
        refused_codes(&report),
        [(PluginSource::User, Some(codes::FIRST_PARTY_ID))]
    );
    assert!(report.refused[0].untrusted_key.is_none());
}

#[tokio::test]
async fn an_unsigned_first_party_id_from_the_persons_folder_is_refused_in_development_mode() {
    let user = tempfile::tempdir().expect("tempdir");
    put(user.path(), API_CLIENT, &other(), false);
    let sources = Sources {
        user: Some(user.path().to_path_buf()),
        ..Sources::default()
    };
    let report = load(&sources, &verifier(&other(), true)).await;
    assert!(report.loaded.is_empty());
    assert_eq!(
        refused_codes(&report),
        [(PluginSource::User, Some(codes::FIRST_PARTY_ID))]
    );
}

#[tokio::test]
async fn the_release_keys_package_loads_from_any_folder_as_first_party() {
    let user = tempfile::tempdir().expect("tempdir");
    put(user.path(), API_CLIENT, &release(), true);
    let sources = Sources {
        user: Some(user.path().to_path_buf()),
        ..Sources::default()
    };
    let report = load(&sources, &verifier(&release(), false)).await;
    assert_eq!(report.loaded.len(), 1, "{:?}", report.refused);
    assert!(report.loaded[0].first_party);
}

#[tokio::test]
async fn another_id_from_the_persons_folder_loads_but_is_not_first_party() {
    let user = tempfile::tempdir().expect("tempdir");
    put(user.path(), "my-api", &other(), true);
    let sources = Sources {
        user: Some(user.path().to_path_buf()),
        ..Sources::default()
    };
    let report = load(&sources, &verifier(&other(), false)).await;
    assert_eq!(report.loaded.len(), 1, "{:?}", report.refused);
    assert!(!report.loaded[0].first_party);
}

#[tokio::test]
async fn the_bundle_loads_and_only_its_release_signed_or_unsigned_package_is_first_party() {
    // Signed by another key in the bundle's folder: it loads (the installation's folder), but
    // it is no first-party plugin.
    let bundle = tempfile::tempdir().expect("tempdir");
    put(bundle.path(), API_CLIENT, &other(), true);
    let sources = Sources {
        bundled: Some(bundle.path().to_path_buf()),
        ..Sources::default()
    };
    let report = load(&sources, &verifier(&other(), false)).await;
    assert_eq!(report.loaded.len(), 1, "{:?}", report.refused);
    assert!(!report.loaded[0].first_party);

    // The release key's: first-party.
    let bundle = tempfile::tempdir().expect("tempdir");
    put(bundle.path(), API_CLIENT, &release(), true);
    let sources = Sources {
        bundled: Some(bundle.path().to_path_buf()),
        ..Sources::default()
    };
    let report = load(&sources, &verifier(&release(), false)).await;
    assert_eq!(report.loaded.len(), 1, "{:?}", report.refused);
    assert!(report.loaded[0].first_party);

    // Unsigned in development mode (a build without the release key): the bundle's own.
    let bundle = tempfile::tempdir().expect("tempdir");
    put(bundle.path(), API_CLIENT, &other(), false);
    let sources = Sources {
        bundled: Some(bundle.path().to_path_buf()),
        ..Sources::default()
    };
    let report = load(&sources, &PluginVerifier::new(true)).await;
    assert_eq!(report.loaded.len(), 1, "{:?}", report.refused);
    assert!(report.loaded[0].first_party);
}

#[test]
fn the_rule_reads_the_id_the_source_the_signature_and_the_key() {
    let rule = first_party();
    let release = key_fingerprint(&release().verifying_key());
    let other = key_fingerprint(&other().verifying_key());
    assert!(rule.reserves(API_CLIENT));
    assert!(!rule.reserves("my-api"));
    assert!(rule.is_release_key(&release));
    assert!(!rule.is_release_key(&other));
    let none = FirstParty::default();
    assert!(!none.reserves(API_CLIENT), "no ids by default");
    assert!(!none.is_release_key(&release), "and no keys");
}

#[test]
fn the_release_rule_holds_the_compiled_in_root() {
    let rule = FirstParty::release(BTreeSet::from([API_CLIENT.to_owned()]));
    let root = crate::sign::root_keys();
    let fingerprint = crate::decode_public_key(root[0].public_key)
        .map(|key| key_fingerprint(&key))
        .expect("the root decodes");
    assert!(rule.is_release_key(&fingerprint));
    assert!(!rule.is_release_key(&key_fingerprint(&signing_key(1).verifying_key())));
}
