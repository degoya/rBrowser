use std::path::{Path, PathBuf};

use rb_process::{OwnProcess, ProcessRole};
use serde_json::json;

use super::*;

// RB-099-32: the diagnostics say what runs from the program folder, by role - never a command
// line, which carries paths and switches a person need not hand on.
#[test]
fn the_processes_are_listed_by_role_and_program() {
    let folder = Path::new("/opt/rbrowser");
    let list = [
        OwnProcess {
            pid: 20,
            parent: 2,
            image: PathBuf::from("/opt/rbrowser/rbrowser"),
            role: ProcessRole::McpBridge,
        },
        OwnProcess {
            pid: 21,
            parent: 10,
            image: PathBuf::from("/opt/rbrowser/node/node"),
            role: ProcessRole::Sidecar,
        },
    ];
    assert_eq!(
        listed(&list, folder),
        json!([
            { "pid": 20, "parent": 2, "role": "mcp-bridge", "program": "rbrowser",
              "what": "MCP bridge (an MCP client such as Claude Code keeps it running)" },
            { "pid": 21, "parent": 10, "role": "sidecar", "program": "node/node", "what": "Node sidecar" },
        ])
    );
}

#[test]
fn a_listing_that_fails_says_why() {
    let failed: std::io::Result<Vec<OwnProcess>> = Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "not here",
    ));
    assert_eq!(
        entry(failed, Path::new("/x")),
        json!({ "error": "not here" })
    );
}
