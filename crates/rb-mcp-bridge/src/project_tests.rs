use std::ffi::OsStr;
use std::path::Path;

use super::{Surroundings, root};

fn here(cwd: &Path) -> Surroundings {
    Surroundings {
        cwd: cwd.to_path_buf(),
        windows: false,
        distro: None,
    }
}

#[test]
fn the_project_is_found_upwards_from_the_working_folder() {
    let dir = tempfile::tempdir().expect("temp dir");
    let project = dir.path().join("site");
    std::fs::create_dir_all(project.join(".rbrowser")).expect("the config folder");
    std::fs::write(project.join(".rbrowser").join("config.json"), "{}").expect("the config");
    let deep = project.join("src").join("pages");
    std::fs::create_dir_all(&deep).expect("a sub folder");
    assert_eq!(root(None, &here(&deep)), Ok(Some(project.clone())));
    assert_eq!(
        root(None, &here(dir.path())),
        Ok(None),
        "above the project: none, and never the last one"
    );
}

#[test]
fn a_given_folder_is_made_absolute_and_must_exist() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::create_dir_all(dir.path().join("site")).expect("the folder");
    assert_eq!(
        root(Some(OsStr::new("./site")), &here(dir.path())),
        Ok(Some(dir.path().join("site")))
    );
    let missing = root(Some(OsStr::new("gone")), &here(dir.path())).expect_err("no folder");
    assert!(missing.1.contains("is not a folder"), "{}", missing.1);
    assert_eq!(missing.0, crate::run::exit::NO_PROJECT);
}

#[test]
fn a_linux_path_needs_its_distribution_on_windows() {
    let surroundings = Surroundings {
        cwd: Path::new(r"C:\work").to_path_buf(),
        windows: true,
        distro: None,
    };
    let refused = root(Some(OsStr::new("/home/me/site")), &surroundings).expect_err("no distro");
    assert_eq!(refused.0, crate::run::exit::USAGE);
    assert!(refused.1.contains("WSL distribution"), "{}", refused.1);
}

#[test]
fn the_distribution_comes_from_the_share_or_the_environment() {
    let on_share = Surroundings::new(
        Path::new(r"\\wsl.localhost\Ubuntu\home\me\site"),
        true,
        None,
    );
    assert_eq!(on_share.distro.as_deref(), Some("Ubuntu"));
    let from_env = Surroundings::new(Path::new(r"C:\work"), true, Some("Debian".to_owned()));
    assert_eq!(from_env.distro.as_deref(), Some("Debian"));
    let invalid = Surroundings::new(Path::new(r"C:\work"), true, Some("a/b".to_owned()));
    assert_eq!(invalid.distro, None);
}
