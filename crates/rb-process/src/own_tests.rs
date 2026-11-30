use std::path::{Path, PathBuf};

use super::*;

fn process(pid: u32, parent: u32, image: &str, role: ProcessRole) -> OwnProcess {
    OwnProcess {
        pid,
        parent,
        image: PathBuf::from(image),
        role,
    }
}

// RB-099-32: what still runs from the program folder after rBrowser closed.
#[test]
fn an_image_is_inside_a_folder_at_any_depth_and_without_case_on_windows() {
    let folder = Path::new("/opt/rbrowser");
    assert!(is_inside(
        Path::new("/opt/rbrowser/rbrowser"),
        folder,
        false
    ));
    assert!(is_inside(
        Path::new("/opt/rbrowser/node/node"),
        folder,
        false
    ));
    assert!(!is_inside(
        Path::new("/opt/rbrowser-old/rbrowser"),
        folder,
        false
    ));
    assert!(!is_inside(
        Path::new("/opt/RBROWSER/rbrowser"),
        folder,
        false
    ));
    assert!(is_inside(
        Path::new(r"C:\TOOLS\rBrowser\rbrowser.exe"),
        Path::new(r"C:\Tools\rbrowser"),
        true
    ));
    assert!(!is_inside(
        Path::new(r"C:\Tools\rbrowser2\rbrowser.exe"),
        Path::new(r"C:\Tools\rbrowser"),
        true
    ));
}

#[test]
fn the_leftovers_of_a_browser_process_are_its_own_cef_children_only() {
    let list = [
        process(10, 1, "rbrowser.exe", ProcessRole::Browser),
        process(11, 10, "rbrowser.exe", ProcessRole::Renderer),
        process(12, 10, "rbrowser.exe", ProcessRole::Crashpad),
        process(13, 10, "node.exe", ProcessRole::Sidecar),
        process(14, 10, "rbrowser.exe", ProcessRole::Browser),
        process(20, 2, "rbrowser.exe", ProcessRole::McpBridge),
        process(21, 20, "rbrowser.exe", ProcessRole::Gpu),
    ];
    let pids: Vec<u32> = leftover_children(&list, 10).iter().map(|p| p.pid).collect();
    assert_eq!(
        pids,
        [11],
        "never the sidecar, another window or another's child"
    );
    assert!(
        own_crash_handler(&list[2], 10),
        "the crash handler ends after its clients"
    );
    assert!(!own_crash_handler(&list[1], 10));
}

#[test]
fn the_holders_of_a_folder_are_every_process_but_the_asker() {
    let list = [
        process(5, 1, "rbrowser-updater.exe", ProcessRole::Updater),
        process(20, 2, "rbrowser.exe", ProcessRole::McpBridge),
    ];
    let pids: Vec<u32> = holders(&list, 5).iter().map(|p| p.pid).collect();
    assert_eq!(pids, [20]);
}

#[test]
fn a_process_is_described_by_its_role_its_pid_and_its_file_in_the_folder() {
    let folder = Path::new("/opt/rbrowser");
    let bridge = process(20, 2, "/opt/rbrowser/rbrowser", ProcessRole::McpBridge);
    assert_eq!(
        describe(&bridge, folder),
        "MCP bridge (an MCP client such as Claude Code keeps it running), pid 20, rbrowser"
    );
    let sidecar = process(21, 2, "/opt/rbrowser/node/node", ProcessRole::Sidecar);
    assert_eq!(
        describe(&sidecar, folder),
        "Node sidecar, pid 21, node/node"
    );
    assert_eq!(
        describe_all(&[&bridge, &sidecar], folder),
        "MCP bridge (an MCP client such as Claude Code keeps it running), pid 20, rbrowser; \
         Node sidecar, pid 21, node/node"
    );
}

/// The listing on Linux reads `/proc`: the test runs from its own folder.
#[cfg(target_os = "linux")]
#[test]
fn the_listing_finds_this_process_in_its_folder() {
    let exe = std::env::current_exe().expect("the test's program");
    let folder = exe.parent().expect("a folder");
    let list = processes_in(folder).expect("the listing");
    let own = list
        .iter()
        .find(|process| process.pid == std::process::id())
        .expect("this process is listed");
    assert_eq!(own.role, ProcessRole::Other);
    assert!(own.parent > 0);
    let elsewhere = processes_in(Path::new("/nonexistent-rbrowser-folder")).expect("the listing");
    assert!(elsewhere.is_empty());
}

/// Elsewhere than Linux and Windows nothing is listed, and nothing is ended.
#[cfg(not(any(target_os = "linux", windows)))]
#[test]
fn the_listing_is_unsupported_elsewhere() {
    let error = processes_in(Path::new("/")).expect_err("unsupported");
    assert_eq!(error.kind(), std::io::ErrorKind::Unsupported);
}

/// `/proc/<pid>/stat`: a name with spaces and parentheses, then the state and the parent.
#[cfg(target_os = "linux")]
#[test]
fn the_parent_is_read_after_the_name_in_parentheses() {
    assert_eq!(platform::parent_of("42 (rbrowser) S 7 42 42 0"), Some(7));
    assert_eq!(platform::parent_of("43 (a (b) c) R 9 1"), Some(9));
    assert_eq!(platform::parent_of("garbage"), None);
}

/// `/proc/<pid>/cmdline`: NUL-ended arguments as one line, quoted where they hold a space.
#[cfg(target_os = "linux")]
#[test]
fn the_arguments_become_one_line_as_windows_writes_it() {
    let line = platform::command_line(b"/opt/r/rbrowser\0--project\0/srv/my site\0mcp\0");
    assert_eq!(line, "/opt/r/rbrowser --project \"/srv/my site\" mcp");
    assert_eq!(
        crate::role::role_of("/opt/r/rbrowser", &line),
        ProcessRole::McpBridge
    );
}

/// Review of RB-099-32: where nothing can be ended (Linux, macOS) the end neither waits nor
/// warns - it lists once, and a CEF child still running counts as running.
#[test]
fn where_nothing_can_be_ended_the_end_lists_once_and_waits_not() {
    let mut listed = 0;
    let report = sweep(
        || {
            listed += 1;
            Ok(vec![process(
                11,
                10,
                "/opt/r/rbrowser",
                ProcessRole::Utility,
            )])
        },
        10,
        Duration::from_secs(3600),
        None::<fn(&OwnProcess) -> std::io::Result<()>>,
    )
    .expect("the listing");
    assert_eq!(listed, 1, "no wait");
    assert!(report.ended.is_empty() && report.failed.is_empty());
    assert_eq!(report.running.len(), 1);
}

/// Where processes can be ended, a child still running when the grace is over is ended, and a
/// child gone in time is not.
#[test]
fn a_child_left_after_the_grace_is_ended_and_one_gone_in_time_is_not() {
    let child = process(11, 10, "/opt/r/rbrowser", ProcessRole::Renderer);
    let mut ended = Vec::new();
    let report = sweep(
        || Ok(vec![child.clone()]),
        10,
        Duration::ZERO,
        Some(|process: &OwnProcess| {
            ended.push(process.pid);
            Ok(())
        }),
    )
    .expect("the listing");
    assert_eq!(ended, [11]);
    assert_eq!(report.ended.len(), 1);

    let mut rounds = 0;
    let report = sweep(
        || {
            rounds += 1;
            Ok(if rounds == 1 {
                vec![child.clone()]
            } else {
                Vec::new()
            })
        },
        10,
        Duration::from_secs(3600),
        Some(|_: &OwnProcess| -> std::io::Result<()> { panic!("nothing is ended") }),
    )
    .expect("the listing");
    assert_eq!(rounds, 2);
    assert!(report.ended.is_empty());
}
