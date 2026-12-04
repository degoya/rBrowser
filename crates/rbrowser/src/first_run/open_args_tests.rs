use serde_json::json;

use super::*;

fn invalid(args: &Value) -> String {
    match parse(args) {
        Err(CommandError::InvalidArgs(why)) => why,
        other => panic!("expected InvalidArgs, got {other:?}"),
    }
}

#[test]
fn without_a_folder_the_routes_are_as_before() {
    assert_eq!(route(None, None), "setup");
    assert_eq!(route(Some("plugins"), None), "setup");
    assert_eq!(route(Some("project"), None), "setup/project");
}

#[test]
fn the_folder_rides_on_the_project_step_percent_encoded() {
    assert_eq!(
        route(Some("project"), Some("/home/me/my shop")),
        "setup/project?folder=%2Fhome%2Fme%2Fmy%20shop"
    );
    // `#`, `?`, `&`, `=`, `+` and `%` never end the hash, start a second query or read as a space.
    assert_eq!(
        route(Some("project"), Some("/a#b?c&d=e+f%g")),
        "setup/project?folder=%2Fa%23b%3Fc%26d%3De%2Bf%25g"
    );
    // The unreserved characters stay.
    assert_eq!(
        route(Some("project"), Some("/A-z_0.9~")),
        "setup/project?folder=%2FA-z_0.9~"
    );
}

#[test]
fn non_ascii_is_encoded_byte_by_byte_as_utf8() {
    assert_eq!(
        route(Some("project"), Some("/home/j\u{fc}rgen/\u{65e5}")),
        "setup/project?folder=%2Fhome%2Fj%C3%BCrgen%2F%E6%97%A5"
    );
}

#[test]
fn windows_and_wsl_paths_keep_every_backslash_and_the_drive() {
    assert_eq!(
        route(Some("project"), Some(r"C:\Users\me\shop")),
        "setup/project?folder=C%3A%5CUsers%5Cme%5Cshop"
    );
    assert_eq!(
        route(
            Some("project"),
            Some(r"\\wsl.localhost\Ubuntu\home\me\shop")
        ),
        "setup/project?folder=%5C%5Cwsl.localhost%5CUbuntu%5Chome%5Cme%5Cshop"
    );
}

#[test]
fn a_folder_belongs_to_the_project_step_only() {
    assert_eq!(route(None, Some("/home/me")), "setup");
    assert_eq!(route(Some("plugins"), Some("/home/me")), "setup");
}

#[test]
fn the_arguments_of_today_still_parse() {
    assert_eq!(parse(&Value::Null), Ok(OpenArgs::default()));
    assert_eq!(parse(&json!({})), Ok(OpenArgs::default()));
    assert_eq!(
        parse(&json!({ "step": "project" })),
        Ok(OpenArgs {
            step: Some("project".to_owned()),
            folder: None
        })
    );
    // A step that is no string opened the start, and still does.
    assert_eq!(parse(&json!({ "step": 3 })), Ok(OpenArgs::default()));
}

#[test]
fn an_existing_absolute_folder_is_taken() {
    let dir = tempfile::tempdir().expect("temp dir");
    let folder = dir.path().to_string_lossy().into_owned();
    assert_eq!(
        parse(&json!({ "step": "project", "folder": folder })),
        Ok(OpenArgs {
            step: Some("project".to_owned()),
            folder: Some(folder.clone())
        })
    );
}

#[test]
fn anything_else_is_refused_at_the_boundary() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("file.txt");
    std::fs::write(&file, "x").expect("writes");
    let missing = dir.path().join("missing");
    let existing = dir.path().to_string_lossy().into_owned();

    assert_eq!(invalid(&json!("project")), "expected an object");
    assert_eq!(invalid(&json!(["project"])), "expected an object");
    assert_eq!(
        invalid(&json!({ "step": "project", "path": existing })),
        "unknown argument `path`"
    );
    assert_eq!(
        invalid(&json!({ "step": "project", "folder": 7 })),
        "`folder` is a string"
    );
    assert_eq!(
        invalid(&json!({ "step": "project", "folder": "shop" })),
        "`folder` is an absolute path"
    );
    assert_eq!(
        invalid(&json!({ "step": "project", "folder": "" })),
        "`folder` is an absolute path"
    );
    // The page drops a folder with a control character (`folderOfHash`): refused here first.
    assert_eq!(
        invalid(&json!({ "step": "project", "folder": "/tmp/a\nb" })),
        "`folder` has a control character"
    );
    assert_eq!(
        invalid(&json!({ "step": "project", "folder": missing.to_string_lossy() })),
        "`folder` is no existing folder"
    );
    assert_eq!(
        invalid(&json!({ "step": "project", "folder": file.to_string_lossy() })),
        "`folder` is no existing folder"
    );
    assert_eq!(
        invalid(&json!({ "folder": existing })),
        "`folder` goes with `step: project`"
    );
    assert_eq!(
        invalid(&json!({ "step": "plugins", "folder": existing })),
        "`folder` goes with `step: project`"
    );
}
