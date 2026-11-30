use std::path::{Path, PathBuf};

use super::{
    Located, Manifest, bridge_file_name, copy_path, is_program_name, local_of_copy, locate_beside,
    locate_copy, manifest_path, program_file_name, read_manifest, retired_dir, retired_name,
};

#[test]
fn the_copy_lives_in_the_local_folder_under_one_stable_name() {
    let local = Path::new(r"C:\Users\me\AppData\Local\rBrowser");
    assert_eq!(
        copy_path(local, true),
        local.join("mcp-bridge").join("rbrowser-mcp.exe")
    );
    assert_eq!(
        copy_path(Path::new("/state/rBrowser"), false),
        PathBuf::from("/state/rBrowser/mcp-bridge/rbrowser-mcp")
    );
    assert_eq!(
        manifest_path(local),
        local.join("mcp-bridge").join("bridge.json")
    );
    assert_eq!(retired_dir(local), local.join("mcp-bridge").join("retired"));
    assert_eq!(bridge_file_name(true), "rbrowser-mcp.exe");
    assert_eq!(program_file_name(true), "rbrowser.exe");
    assert_eq!(program_file_name(false), "rbrowser");
}

#[test]
fn the_copy_knows_its_local_folder_by_its_place() {
    let local = Path::new("/state/rBrowser");
    assert_eq!(
        local_of_copy(&copy_path(local, false)),
        Some(local.to_path_buf())
    );
    assert_eq!(
        local_of_copy(Path::new("/opt/rbrowser/rbrowser-mcp")),
        None,
        "beside the program it is no copy"
    );
    assert_eq!(local_of_copy(Path::new("rbrowser-mcp")), None);
}

#[test]
fn a_retired_copy_gets_a_name_of_its_own() {
    assert_eq!(
        retired_name("1764300000-123-4", "rbrowser-mcp.exe"),
        "1764300000-123-4-rbrowser-mcp.exe"
    );
}

#[test]
fn the_copy_takes_program_and_settings_from_its_manifest() {
    let dir = tempfile::tempdir().expect("temp dir");
    let local = dir.path().join("rBrowser");
    let own = copy_path(&local, false);
    std::fs::create_dir_all(own.parent().expect("a folder")).expect("the folder");
    let program = dir
        .path()
        .join("app")
        .join(program_file_name(cfg!(windows)));
    let settings = dir.path().join("settings.json");
    let manifest = Manifest::new(&program, Some(settings.as_path()));
    std::fs::write(
        manifest_path(&local),
        serde_json::to_vec(&manifest).expect("JSON"),
    )
    .expect("the manifest");
    assert_eq!(
        read_manifest(&manifest_path(&local)),
        Some(manifest.clone())
    );
    assert_eq!(
        locate_copy(&own),
        Some(Located {
            local: local.clone(),
            program: Some(program),
            settings: Some(dir.path().join("settings.json")),
        })
    );
}

#[test]
fn a_copy_without_a_manifest_still_forwards() {
    let dir = tempfile::tempdir().expect("temp dir");
    let own = copy_path(dir.path(), false);
    assert_eq!(
        locate_copy(&own),
        Some(Located {
            local: dir.path().to_path_buf(),
            program: None,
            settings: None,
        })
    );
}

/// The manifest names the program the bridge may start: anything but rBrowser's program, a
/// relative path or a file too large to be one is not taken.
#[test]
fn a_manifest_that_names_another_program_is_not_taken() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("bridge.json");
    let write = |value: serde_json::Value| {
        std::fs::write(&path, value.to_string()).expect("the manifest");
    };
    let program = dir.path().join(program_file_name(cfg!(windows)));
    write(serde_json::json!({ "version": 1, "program": program }));
    assert!(read_manifest(&path).is_some(), "the program itself");
    write(serde_json::json!({ "version": 1, "program": dir.path().join("cmd.exe") }));
    assert_eq!(read_manifest(&path), None, "another program");
    write(serde_json::json!({ "version": 1, "program": program_file_name(cfg!(windows)) }));
    assert_eq!(read_manifest(&path), None, "a relative path");
    write(serde_json::json!({ "version": 2, "program": program }));
    assert_eq!(read_manifest(&path), None, "another version");
    std::fs::write(&path, vec![b' '; 8 * 1024]).expect("the manifest");
    assert_eq!(read_manifest(&path), None, "too large");
}

#[test]
fn beside_the_program_it_starts_its_sibling() {
    let own = Path::new("/opt/rbrowser/rbrowser-mcp");
    assert_eq!(
        locate_beside(
            own,
            false,
            Some(PathBuf::from("/state/rBrowser")),
            Some(PathBuf::from("/config/rbrowser/settings.json")),
        ),
        Some(Located {
            local: PathBuf::from("/state/rBrowser"),
            program: Some(PathBuf::from("/opt/rbrowser/rbrowser")),
            settings: Some(PathBuf::from("/config/rbrowser/settings.json")),
        })
    );
    assert_eq!(
        locate_beside(own, false, None, None),
        None,
        "no local folder: no instance file to read"
    );
}

#[test]
fn the_program_is_rbrowser_or_its_development_build() {
    assert!(is_program_name("rbrowser.exe", true));
    assert!(is_program_name("rbrowser-nosandbox.exe", true));
    assert!(
        !is_program_name("rbrowser", true),
        "no program on Windows without .exe"
    );
    assert!(
        !is_program_name("rbrowser-mcp.exe", true),
        "never the bridge itself"
    );
    assert!(!is_program_name("rbrowser-updater.exe", true));
    assert!(is_program_name("rbrowser", false));
    assert!(!is_program_name("rbrowser.exe", false));
}
