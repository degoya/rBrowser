use std::path::{Path, PathBuf};

use super::*;
use crate::cef_runtime::check::check;
use crate::cef_runtime::layout::{Platform, WINDOWS};
use crate::cef_runtime::test_support::{PINNED, distribution, write};

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// An installation: the program files that must sit beside `libcef.dll`, and the rest.
fn installation(dir: &Path) -> PathBuf {
    for file in [
        "rbrowser.exe",
        "rbrowser.dll",
        "rbrowser.pdb",
        "libcef.dll",
        "portable",
    ] {
        write(&dir.join(file), &format!("installed {file}"));
    }
    write(&dir.join("ui/index.html"), "<html>");
    dir.join("rbrowser.exe")
}

fn names(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|item| item.to.to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn the_folder_names_the_version_the_runtime_and_the_installation() {
    let install = install_key(Path::new(r"C:\Tools\rbrowser"), true);
    assert_eq!(install.len(), 8);
    assert_eq!(
        install,
        install_key(Path::new(r"c:\tools\RBROWSER\"), true),
        "the same folder on Windows, written otherwise"
    );
    assert_ne!(
        install_key(Path::new("/opt/rbrowser"), false),
        install_key(Path::new("/opt/RBROWSER"), false),
        "case counts elsewhere"
    );
    assert_ne!(
        install,
        install_key(Path::new(r"C:\Tools\rbrowser-2"), true)
    );
    assert_eq!(
        folder_name(PINNED, DIGEST, &install),
        format!("158.0.6-01234567-{install}")
    );
}

#[test]
fn the_plan_takes_the_listed_runtime_and_the_installations_programs() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("cef");
    distribution(&source, PINNED);
    write(
        &source.join("Release/bootstrap.exe"),
        "the person's bootstrap",
    );
    write(&source.join("Release/version.dll"), "planted");
    write(&source.join("Release/libcef.lib"), "not shipped");
    write(&source.join("Resources/locales/de.pak"), "de");
    write(&source.join("Resources/locales/evil.dll"), "planted");
    let install = dir.path().join("install");
    installation(&install);
    let found = check(&source, PINNED, Platform::Windows).expect("passes");
    let plan = plan_flat(&found, &install, &WINDOWS).expect("planned");
    let runtime = names(&plan.runtime);
    for wanted in [
        "libcef.dll",
        "chrome_elf.dll",
        "vk_swiftshader_icd.json",
        "icudtl.dat",
        "resources.pak",
        "locales/en-US.pak",
        "locales/de.pak",
    ] {
        assert!(
            runtime.contains(&wanted.to_owned()),
            "{wanted} in {runtime:?}"
        );
    }
    for unwanted in [
        "version.dll",
        "libcef.lib",
        "bootstrap.exe",
        "locales/evil.dll",
    ] {
        assert!(
            !runtime.contains(&unwanted.to_owned()),
            "{unwanted} in {runtime:?}"
        );
    }
    assert_eq!(
        names(&plan.program),
        ["rbrowser.exe", "rbrowser.dll", "rbrowser.pdb"]
    );
    let exe = plan
        .program
        .iter()
        .find(|item| item.to == Path::new("rbrowser.exe"))
        .expect("the program");
    assert_eq!(
        exe.from,
        install.join("rbrowser.exe"),
        "the installation's rbrowser.exe, never the person's bootstrap"
    );
    assert_eq!(plan.exe, Path::new("rbrowser.exe"));
    let libcef = plan
        .runtime
        .iter()
        .find(|item| item.to == Path::new("libcef.dll"))
        .expect("the runtime");
    assert_eq!(
        libcef.from,
        source.join("Release/libcef.dll"),
        "never the installation's"
    );
}

#[test]
fn an_installation_without_its_programs_cannot_be_copied() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("cef");
    distribution(&source, PINNED);
    let found = check(&source, PINNED, Platform::Windows).expect("passes");
    let error = plan_flat(&found, &dir.path().join("empty"), &WINDOWS).expect_err("no program");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn a_folder_without_a_readable_marker_is_no_copy() {
    let dir = tempfile::tempdir().expect("temp dir");
    assert_eq!(read_marker(dir.path()), None);
    write(&dir.path().join(MARKER), "{");
    assert_eq!(read_marker(dir.path()), None);
    write(
        &dir.path().join(MARKER),
        r#"{ "program": "relative/rbrowser.exe", "source": "C:/cef" }"#,
    );
    assert_eq!(read_marker(dir.path()), None, "only an absolute program");
    let program = dir.path().join("install/rbrowser.exe");
    write_marker(dir.path(), &program, "C:/cef").expect("written");
    assert_eq!(
        read_marker(dir.path()),
        Some(Marker {
            program,
            source: "C:/cef".to_owned()
        })
    );
}

#[test]
fn the_marker_lies_beside_the_executable_or_beside_the_bundle() {
    assert_eq!(
        marker_dir_of(Path::new("/local/cef-runtime/158.0.6-a-b/rbrowser.exe")),
        Some(PathBuf::from("/local/cef-runtime/158.0.6-a-b"))
    );
    assert_eq!(
        marker_dir_of(Path::new(
            "/local/cef-runtime/158.0.6-a-b/rBrowser.app/Contents/MacOS/rbrowser"
        )),
        Some(PathBuf::from("/local/cef-runtime/158.0.6-a-b"))
    );
    assert_eq!(
        marker_dir_of(Path::new("/opt/Contents/MacOS/rbrowser")),
        Some(PathBuf::from("/opt/Contents/MacOS")),
        "no bundle without .app"
    );
}

#[test]
fn only_a_folder_directly_in_the_runtime_folder_is_a_copy() {
    let dir = tempfile::tempdir().expect("temp dir");
    let base = dir.path().join("rBrowser/cef-runtime");
    let copy = base.join("158.0.6-a-b");
    write(&copy.join("rbrowser.exe"), "x");
    let bases = [base.clone()];
    assert!(is_copy_dir(&copy, &bases));
    assert!(!is_copy_dir(dir.path(), &bases));
    assert!(!is_copy_dir(&copy.join("deeper"), &bases));
    assert!(!is_copy_dir(&base, &bases));
    assert!(is_below_base(&copy.join("rbrowser.exe"), &bases));
    assert!(!is_below_base(
        &dir.path().join("install/rbrowser.exe"),
        &bases
    ));
}

/// RB-100-11 review, finding 1: `current_exe` is canonical, the local folder may not be (a
/// symlinked home). Both sides are made canonical, so the copy knows it is one.
#[cfg(unix)]
#[test]
fn a_symlinked_local_folder_still_finds_the_copy() {
    let dir = tempfile::tempdir().expect("temp dir");
    let real_home = dir.path().join("data/home");
    let copy = real_home.join(".local/state/rBrowser/cef-runtime/158.0.6-a-b");
    write(&copy.join("rbrowser"), "x");
    let linked_home = dir.path().join("home");
    std::os::unix::fs::symlink(&real_home, &linked_home).expect("symlink");
    let bases = [linked_home.join(".local/state/rBrowser/cef-runtime")];
    let running = std::fs::canonicalize(copy.join("rbrowser")).expect("canonical");
    let marker_dir = marker_dir_of(&running).expect("folder");
    assert!(is_copy_dir(&marker_dir, &bases));
    assert!(is_below_base(&running, &bases), "never a copy of a copy");
}
