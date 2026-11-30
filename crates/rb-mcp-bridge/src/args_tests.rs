use std::ffi::OsString;

use super::{Invocation, parse};

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

#[test]
fn the_entries_mcp_argument_is_taken_or_left_out() {
    let bridge = Invocation::Bridge { project: None };
    assert_eq!(parse(args(&[])), Ok(bridge.clone()));
    assert_eq!(parse(args(&["mcp"])), Ok(bridge));
}

#[test]
fn a_project_is_given_either_way() {
    let project = Invocation::Bridge {
        project: Some(OsString::from("/home/me/site")),
    };
    assert_eq!(
        parse(args(&["mcp", "--project", "/home/me/site"])),
        Ok(project.clone())
    );
    assert_eq!(parse(args(&["--project=/home/me/site"])), Ok(project));
}

#[test]
fn help_and_version_answer_without_a_bridge() {
    assert_eq!(parse(args(&["--help"])), Ok(Invocation::Help));
    assert_eq!(parse(args(&["mcp", "-h"])), Ok(Invocation::Help));
    assert_eq!(parse(args(&["--version"])), Ok(Invocation::Version));
}

#[test]
fn anything_else_is_refused_with_its_name() {
    let refused = parse(args(&["--port", "1"])).expect_err("unknown");
    assert!(refused.contains("--port"), "{refused}");
    let refused = parse(args(&["mcp", "tools"])).expect_err("the app's command");
    assert!(refused.contains("rbrowser mcp tools"), "{refused}");
    assert!(parse(args(&["--project"])).is_err(), "a folder is missing");
    assert!(
        parse(args(&["--project", "a", "--project", "b"])).is_err(),
        "one project"
    );
    assert!(
        parse(args(&["mcp", "mcp"])).is_err(),
        "mcp comes first only"
    );
}
