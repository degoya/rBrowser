use std::ffi::OsStr;
use std::path::Path;

use super::*;

const LOCAL: &str = r"C:\Users\agent\AppData\Local";
const DEV_COPY: &str = r"C:\Users\agent\AppData\Local\rbrowser-dev";
const CHECKOUT: &str = "/home/agent/rbrowser";
const FIXTURE: &str = "/home/agent/rbrowser/tests/fixtures/agent-project";

/// Only the checkout at [`CHECKOUT`] carries the marker file.
fn in_checkout(path: &Path) -> bool {
    path == Path::new(CHECKOUT).join("crates/rbrowser/Cargo.toml")
}

fn checked(
    portable: Option<&str>,
    local: Option<&str>,
    project: Option<&str>,
) -> Result<(), Refusal> {
    check(
        portable.map(Path::new),
        local.map(OsStr::new),
        project.map(Path::new),
        in_checkout,
    )
}

#[test]
fn the_dev_copy_and_a_fixture_project_switch_mcp_on() {
    assert_eq!(checked(Some(DEV_COPY), Some(LOCAL), Some(FIXTURE)), Ok(()));
    let deeper = format!("{FIXTURE}/site");
    assert_eq!(checked(Some(DEV_COPY), Some(LOCAL), Some(&deeper)), Ok(()));
}

#[test]
fn the_case_slashes_and_a_trailing_separator_of_the_dev_folder_do_not_matter() {
    let written = "c:/users/AGENT/appdata/local/RBrowser-Dev/";
    assert_eq!(
        checked(
            Some(written),
            Some(r"C:\Users\agent\AppData\Local\"),
            Some(FIXTURE)
        ),
        Ok(())
    );
    let verbatim = r"\\?\C:\Users\agent\AppData\Local\rbrowser-dev";
    assert_eq!(checked(Some(verbatim), Some(LOCAL), Some(FIXTURE)), Ok(()));
}

#[test]
fn a_program_outside_the_portable_mode_is_refused() {
    // The installed program, or the dev copy without its `portable` marker: its data would be
    // the person's own `%LOCALAPPDATA%\rBrowser`.
    assert_eq!(
        checked(None, Some(LOCAL), Some(FIXTURE)),
        Err(Refusal::NotDevCopy)
    );
}

#[test]
fn a_portable_program_anywhere_else_is_refused() {
    for folder in [
        r"C:\Tools\browser",
        r"C:\Users\agent\AppData\Local\rbrowser-e2e",
        r"C:\Users\agent\AppData\Local\rbrowser-dev2",
        r"C:\Users\agent\AppData\Local\rbrowser-dev\sub",
        r"C:\Users\agent\AppData\Local",
        r"D:\Users\agent\AppData\Local\rbrowser-dev",
    ] {
        assert_eq!(
            checked(Some(folder), Some(LOCAL), Some(FIXTURE)),
            Err(Refusal::NotDevCopy),
            "{folder}"
        );
    }
}

#[test]
fn without_a_local_app_data_folder_nothing_is_the_dev_copy() {
    assert_eq!(
        checked(Some(DEV_COPY), None, Some(FIXTURE)),
        Err(Refusal::NotDevCopy)
    );
    assert_eq!(
        checked(Some(DEV_COPY), Some(""), Some(FIXTURE)),
        Err(Refusal::NotDevCopy)
    );
    // `rbrowser-dev` alone is not the dev copy of an empty LOCALAPPDATA.
    assert_eq!(
        checked(Some("rbrowser-dev"), Some(""), Some(FIXTURE)),
        Err(Refusal::NotDevCopy)
    );
}

#[test]
fn without_a_project_nothing_is_switched_on() {
    assert_eq!(
        checked(Some(DEV_COPY), Some(LOCAL), None),
        Err(Refusal::NotFixture)
    );
}

#[test]
fn a_project_outside_tests_fixtures_is_refused() {
    for project in [
        "/home/agent/site",
        "/home/agent/rbrowser",
        "/home/agent/rbrowser/tests",
        "/home/agent/rbrowser/tests/e2e",
        "/home/agent/rbrowser/fixtures/agent-project",
        "/home/agent/rbrowser/tests/fixtures-other/agent-project",
    ] {
        assert_eq!(
            checked(Some(DEV_COPY), Some(LOCAL), Some(project)),
            Err(Refusal::NotFixture),
            "{project}"
        );
    }
}

#[test]
fn the_fixtures_folder_itself_is_no_fixture_project() {
    let folder = "/home/agent/rbrowser/tests/fixtures";
    assert_eq!(
        checked(Some(DEV_COPY), Some(LOCAL), Some(folder)),
        Err(Refusal::NotFixture)
    );
}

#[test]
fn tests_fixtures_outside_an_rbrowser_checkout_is_refused() {
    let elsewhere = "/home/agent/shop/tests/fixtures/agent-project";
    assert_eq!(
        checked(Some(DEV_COPY), Some(LOCAL), Some(elsewhere)),
        Err(Refusal::NotFixture)
    );
}

#[test]
fn a_project_path_with_parent_steps_is_refused() {
    let climbing = "/home/agent/rbrowser/tests/fixtures/../../../site";
    assert_eq!(
        checked(Some(DEV_COPY), Some(LOCAL), Some(climbing)),
        Err(Refusal::NotFixture)
    );
}

#[test]
fn the_dev_copy_is_checked_before_the_project() {
    assert_eq!(checked(None, None, None), Err(Refusal::NotDevCopy));
}

#[test]
fn the_refusals_name_what_is_needed_and_no_path() {
    let dev = Refusal::NotDevCopy.to_string();
    assert!(
        dev.contains("rbrowser-dev") && dev.contains("portable"),
        "{dev}"
    );
    let fixture = Refusal::NotFixture.to_string();
    assert!(fixture.contains("tests/fixtures/"), "{fixture}");
}

#[test]
fn the_flag_is_off_in_a_process_that_never_passed_the_check() {
    // No test of this binary calls `force`: the server follows `mcp.enabled` alone.
    assert!(!forced());
}
