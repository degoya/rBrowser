use std::path::{Path, PathBuf};

use super::command_exe;

#[test]
fn on_windows_the_copy_in_the_local_folder_is_registered() {
    let exe = Path::new(r"C:\Tools\rbrowser\rbrowser.exe");
    let local = Path::new(r"C:\Users\me\AppData\Local\rBrowser");
    let copy = local.join("mcp-bridge").join("rbrowser-mcp.exe");
    assert_eq!(command_exe(exe, Some(local), true, &|_| true), copy);
}

#[test]
fn elsewhere_the_bridge_beside_the_program_is_registered() {
    let exe = Path::new("/opt/rbrowser/rbrowser");
    assert_eq!(
        command_exe(exe, Some(Path::new("/state/rBrowser")), false, &|_| true),
        PathBuf::from("/opt/rbrowser/rbrowser-mcp")
    );
}

/// A build without the bridge, or a copy not made yet: the program itself, `rbrowser mcp`, as
/// before - an entry that works is never traded for one that does not.
#[test]
fn without_the_bridge_the_program_itself_is_registered() {
    let exe = Path::new(r"C:\Tools\rbrowser\rbrowser.exe");
    let local = Path::new(r"C:\Users\me\AppData\Local\rBrowser");
    assert_eq!(command_exe(exe, Some(local), true, &|_| false), exe);
    assert_eq!(
        command_exe(exe, None, true, &|_| true),
        exe,
        "no local folder"
    );
    let unix = Path::new("/opt/rbrowser/rbrowser");
    assert_eq!(command_exe(unix, None, false, &|_| false), unix);
}
