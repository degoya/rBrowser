//! Several bundled packages of one plugin (RB-100-70). The fixture is `loader_tests`.

use super::*;
use crate::loader::LoadReport;

/// The bundled `packages` of `alpha`, by version, loaded together.
async fn load_bundled(packages: &[(&str, Vec<u8>)]) -> LoadReport {
    let bundled = tempfile::tempdir().expect("tempdir");
    for (version, package) in packages {
        let file = bundled.path().join(format!("alpha-{version}.rbplugin"));
        std::fs::write(file, package).expect("write");
    }
    let sources = Sources {
        bundled: Some(bundled.path().to_path_buf()),
        ..Sources::default()
    };
    let verifier = verifier();
    let mut registry = Registry::new();
    load_all(&sources, &context(&verifier, &DenyAllTrust), &mut registry).await
}

fn broken(package: &[u8]) -> Vec<u8> {
    crate::test_support::tampered(package, "component.wasm", |bytes| bytes.push(0))
}

/// RB-100-70: a bundled folder with two versions of a plugin loads the newer one; the older is no
/// refused duplicate.
#[tokio::test]
async fn the_newer_of_two_bundled_packages_loads() {
    let report = load_bundled(&[
        ("0.9.0", alpha_at("0.9.0", true)),
        ("0.10.0", alpha_at("0.10.0", true)),
    ])
    .await;
    assert_eq!(
        loaded_alpha(&report),
        (PluginSource::Bundled, "0.10.0".to_owned())
    );
    assert_eq!(report.loaded.len(), 1);
    assert!(report.refused.is_empty());
}

/// RB-100-70, review: the version is a claim until the package verified - refused packages leave
/// the next older one to load, which is verified too, and are listed.
#[tokio::test]
async fn refused_bundled_packages_leave_the_next_older_one_to_load() {
    let report = load_bundled(&[
        ("1.0.0", alpha_at("1.0.0", true)),
        ("2.0.0", broken(&alpha_at("2.0.0", true))),
        ("3.0.0", broken(&alpha_at("3.0.0", true))),
    ])
    .await;
    assert_eq!(
        loaded_alpha(&report),
        (PluginSource::Bundled, "1.0.0".to_owned())
    );
    assert_eq!(report.loaded.len(), 1);
    let refused: Vec<String> = report
        .refused
        .iter()
        .filter_map(|entry| Some(entry.claims.as_ref()?.version.to_string()))
        .collect();
    assert_eq!(refused, ["3.0.0", "2.0.0"]);

    let none = load_bundled(&[
        ("1.0.0", broken(&alpha_at("1.0.0", true))),
        ("2.0.0", broken(&alpha_at("2.0.0", true))),
    ])
    .await;
    assert!(none.loaded.is_empty(), "no fallback skips the verification");
    assert_eq!(none.refused.len(), 2);
}
