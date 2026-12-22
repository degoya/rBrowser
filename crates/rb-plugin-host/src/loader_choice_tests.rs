use std::collections::BTreeSet;
use std::path::PathBuf;

use super::{Candidate, Choice, Declared, choose};
use crate::loader::PluginSource;

fn declared(id: &str, version: &str, key: &str) -> Option<Declared> {
    Some(Declared {
        id: id.to_owned(),
        version: semver::Version::parse(version).expect("version"),
        public_key: key.to_owned(),
    })
}

fn candidate(source: PluginSource, file: &str, declared: Option<Declared>) -> Candidate {
    Candidate {
        source,
        path: PathBuf::from(file),
        declared,
    }
}

fn ids(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|id| (*id).to_owned()).collect()
}

/// The packages that load, each with the one behind it.
fn loaded(choice: &Choice) -> Vec<(PluginSource, &str, Option<&str>)> {
    choice
        .load
        .iter()
        .map(|(source, path, fallback)| {
            (
                *source,
                path.to_str().expect("utf-8"),
                fallback.first().and_then(|path| path.to_str()),
            )
        })
        .collect()
}

/// RB-091-04: without a choice (the tests, a folder loaded on its own) every bundled package
/// loads, as before.
#[test]
fn without_a_choice_every_bundled_package_loads() {
    let choice = choose(
        vec![
            candidate(
                PluginSource::Bundled,
                "a.rbplugin",
                declared("a", "1.0.0", "k"),
            ),
            candidate(
                PluginSource::Bundled,
                "b.rbplugin",
                declared("b", "1.0.0", "k"),
            ),
        ],
        None,
    );
    assert_eq!(
        loaded(&choice),
        [
            (PluginSource::Bundled, "a.rbplugin", None),
            (PluginSource::Bundled, "b.rbplugin", None)
        ]
    );
    assert!(choice.available.is_empty());
}

/// RB-091-04 (rDownloader RD-160-05): only the chosen bundled plugins load; the others stay
/// available for the wizard and the catalogue.
#[test]
fn only_the_chosen_bundled_plugins_load_and_the_rest_is_available() {
    let choice = choose(
        vec![
            candidate(
                PluginSource::Bundled,
                "a.rbplugin",
                declared("a", "1.0.0", "k"),
            ),
            candidate(
                PluginSource::Bundled,
                "b.rbplugin",
                declared("b", "1.0.0", "k"),
            ),
            candidate(
                PluginSource::User,
                "c.rbplugin",
                declared("c", "1.0.0", "x"),
            ),
        ],
        Some(&ids(&["a"])),
    );
    assert_eq!(
        loaded(&choice),
        [
            (PluginSource::Bundled, "a.rbplugin", None),
            (PluginSource::User, "c.rbplugin", None)
        ]
    );
    assert_eq!(choice.available, [PathBuf::from("b.rbplugin")]);
}

/// RB-100-70: two bundled packages of one plugin (a new ZIP unpacked over an older folder): the
/// highest version loads, by semver and not by file name, and the older is its fallback.
#[test]
fn of_two_bundled_packages_the_highest_version_loads() {
    for (old, new) in [("0.1.0", "0.2.0"), ("0.9.0", "0.10.0")] {
        for old_first in [true, false] {
            let package = |file: &str, version: &str| {
                candidate(PluginSource::Bundled, file, declared("x", version, "k"))
            };
            let mut found = vec![package("old.rbplugin", old), package("new.rbplugin", new)];
            if !old_first {
                found.reverse();
            }
            let choice = choose(found, Some(&ids(&["x"])));
            assert_eq!(
                loaded(&choice),
                [(PluginSource::Bundled, "new.rbplugin", Some("old.rbplugin"))],
                "{old} and {new}, the older first: {old_first}"
            );
            assert!(choice.superseded.is_empty());
        }
    }
}

/// RB-100-70: every older version is a fallback, the highest first, whatever the file order.
#[test]
fn the_older_bundled_versions_are_tried_from_the_highest_down() {
    let package = |file: &str, version: &str| {
        candidate(PluginSource::Bundled, file, declared("x", version, "k"))
    };
    let choice = choose(
        vec![
            package("1.rbplugin", "0.1.0"),
            package("10.rbplugin", "0.10.0"),
            package("11.rbplugin", "0.11.0"),
            package("9.rbplugin", "0.9.0"),
        ],
        None,
    );
    assert_eq!(
        choice.load,
        [(
            PluginSource::Bundled,
            PathBuf::from("11.rbplugin"),
            ["10.rbplugin", "9.rbplugin", "1.rbplugin"]
                .map(PathBuf::from)
                .to_vec()
        )]
    );
}

/// RB-100-70: at the same version the first one loads and the second is refused as a duplicate,
/// as before.
#[test]
fn bundled_packages_of_the_same_version_stay_in_their_order() {
    let choice = choose(
        vec![
            candidate(
                PluginSource::Bundled,
                "a.rbplugin",
                declared("x", "1.0.0", "k"),
            ),
            candidate(
                PluginSource::Bundled,
                "b.rbplugin",
                declared("x", "1.0.0", "k"),
            ),
        ],
        None,
    );
    assert_eq!(
        loaded(&choice),
        [
            (PluginSource::Bundled, "a.rbplugin", None),
            (PluginSource::Bundled, "b.rbplugin", None)
        ]
    );
    assert!(choice.superseded.is_empty());
}

/// RB-100-70: the person's copy is held against the highest bundled version, and that package is
/// its fallback; a plugin nobody chose is available once, in its highest version.
#[test]
fn a_copy_and_the_available_list_meet_the_highest_bundled_version() {
    let found = |copy: &str| {
        vec![
            candidate(
                PluginSource::Bundled,
                "a-1.rbplugin",
                declared("a", "1.0.0", "k"),
            ),
            candidate(
                PluginSource::Bundled,
                "a-2.rbplugin",
                declared("a", "2.0.0", "k"),
            ),
            candidate(
                PluginSource::User,
                "a-user.rbplugin",
                declared("a", copy, "k"),
            ),
        ]
    };
    let between = choose(found("1.5.0"), Some(&ids(&["a"])));
    assert_eq!(
        loaded(&between),
        [(PluginSource::Bundled, "a-2.rbplugin", Some("a-1.rbplugin"))]
    );
    assert_eq!(between.superseded, [PathBuf::from("a-user.rbplugin")]);
    let newer = choose(found("3.0.0"), Some(&ids(&["a"])));
    assert_eq!(
        newer.load,
        [(
            PluginSource::User,
            PathBuf::from("a-user.rbplugin"),
            ["a-2.rbplugin", "a-1.rbplugin"].map(PathBuf::from).to_vec()
        )]
    );
    assert!(newer.superseded.is_empty());
    let mut unchosen = found("3.0.0");
    unchosen.truncate(2);
    let unchosen = choose(unchosen, Some(&BTreeSet::new()));
    assert_eq!(unchosen.available, [PathBuf::from("a-2.rbplugin")]);
    assert_eq!(unchosen.superseded, [PathBuf::from("a-1.rbplugin")]);
}

/// RB-091-04 (RD-1260-02): a newer copy from the repository that declares the bundle's key
/// stands in for the bundled package, which is held back as its fallback.
#[test]
fn a_newer_copy_of_the_same_key_stands_in_for_the_bundled_package() {
    let choice = choose(
        vec![
            candidate(
                PluginSource::Bundled,
                "a.rbplugin",
                declared("a", "1.0.0", "k"),
            ),
            candidate(
                PluginSource::User,
                "a-user.rbplugin",
                declared("a", "1.1.0", "k"),
            ),
        ],
        Some(&ids(&["a"])),
    );
    assert_eq!(
        loaded(&choice),
        [(PluginSource::User, "a-user.rbplugin", Some("a.rbplugin"))]
    );
    // Held back, not dropped: the loader takes it when the copy is refused (review 2).
    assert!(choice.superseded.is_empty());
}

/// An application update that ships a newer bundle than the copy the repository gave wins, and
/// the same version is the bundle's.
#[test]
fn a_bundle_as_new_or_newer_than_the_copy_wins() {
    for copy in ["1.0.0", "0.9.0"] {
        let choice = choose(
            vec![
                candidate(
                    PluginSource::Bundled,
                    "a.rbplugin",
                    declared("a", "1.0.0", "k"),
                ),
                candidate(
                    PluginSource::User,
                    "a-user.rbplugin",
                    declared("a", copy, "k"),
                ),
            ],
            Some(&ids(&["a"])),
        );
        assert_eq!(
            loaded(&choice),
            [(PluginSource::Bundled, "a.rbplugin", None)]
        );
        assert_eq!(choice.superseded, [PathBuf::from("a-user.rbplugin")]);
    }
}

/// A copy signed by another key never stands in: the bundled package loads first and the copy
/// is refused as a duplicate, as before RB-091-04.
#[test]
fn a_copy_of_another_key_never_stands_in() {
    let choice = choose(
        vec![
            candidate(
                PluginSource::Bundled,
                "a.rbplugin",
                declared("a", "1.0.0", "k"),
            ),
            candidate(
                PluginSource::User,
                "a-user.rbplugin",
                declared("a", "9.0.0", "other"),
            ),
        ],
        Some(&ids(&["a"])),
    );
    assert_eq!(
        loaded(&choice),
        [
            (PluginSource::Bundled, "a.rbplugin", None),
            (PluginSource::User, "a-user.rbplugin", None)
        ]
    );
}

/// A package whose manifest does not read loads, so its refusal is listed.
#[test]
fn an_unreadable_bundled_package_still_loads_to_be_refused() {
    let choice = choose(
        vec![
            candidate(PluginSource::Bundled, "broken.rbplugin", None),
            candidate(PluginSource::Project, "p.rbplugin", None),
        ],
        Some(&BTreeSet::new()),
    );
    assert_eq!(
        loaded(&choice),
        [
            (PluginSource::Bundled, "broken.rbplugin", None),
            (PluginSource::Project, "p.rbplugin", None)
        ]
    );
}
