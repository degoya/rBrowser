use std::path::{Path, PathBuf};

use rb_process::{OwnProcess, ProcessRole};

use super::*;

fn process(pid: u32, image: &str, role: ProcessRole) -> OwnProcess {
    OwnProcess {
        pid,
        parent: 1,
        image: PathBuf::from(image),
        role,
    }
}

// RB-099-32: a switch that cannot replace the folder names what still runs from it - the MCP
// bridge an MCP client keeps, a CEF child left behind - instead of failing without a word.
#[test]
fn the_failure_names_what_still_runs_from_the_folder() {
    let install = Path::new("/opt/rbrowser");
    let list = [
        process(
            7,
            "/opt/rbrowser/data/update/updater/rbrowser-updater",
            ProcessRole::Updater,
        ),
        process(20, "/opt/rbrowser/rbrowser", ProcessRole::McpBridge),
    ];
    let named = summary(&list, install, 7).expect("one holder");
    assert_eq!(
        named,
        "still running from the program folder: MCP bridge (an MCP client such as Claude Code \
         keeps it running), pid 20, rbrowser"
    );
    assert_eq!(
        with_holders(
            "rename rbrowser.dll: access denied".to_owned(),
            Some(named.clone())
        ),
        format!("rename rbrowser.dll: access denied; {named}")
    );
    assert_eq!(with_holders("x".to_owned(), None), "x");
}

#[test]
fn nothing_is_named_when_only_the_updater_runs() {
    let list = [process(
        7,
        "/opt/rbrowser/rbrowser-updater",
        ProcessRole::Updater,
    )];
    assert_eq!(summary(&list, Path::new("/opt/rbrowser"), 7), None);
    assert_eq!(summary(&[], Path::new("/opt/rbrowser"), 7), None);
}
