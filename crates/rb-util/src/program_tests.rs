use std::path::{Path, PathBuf};

use super::resolve;

#[test]
fn the_installation_named_wins_over_the_running_executable() {
    let installed = Path::new("/opt/rbrowser/rbrowser.exe");
    let running = || {
        Some(PathBuf::from(
            "/local/cef-runtime/158.0.6-abcd1234/rbrowser.exe",
        ))
    };
    assert_eq!(
        resolve(Some(installed), running),
        Some(installed.to_path_buf())
    );
}

#[test]
fn without_an_installation_named_the_running_executable_counts() {
    let running = || Some(PathBuf::from("/opt/rbrowser/rbrowser.exe"));
    assert_eq!(
        resolve(None, running),
        Some(PathBuf::from("/opt/rbrowser/rbrowser.exe"))
    );
    assert_eq!(resolve(None, || None), None);
}
