use std::path::Path;

use rb_plugin_host::valid_plugin_id;

use super::super::{PANEL_ORIGIN, resource};
use super::*;

/// The runtime's ABI and path, as the panel build names them (`vite.runtime.ts`).
const VITE_RUNTIME: &str = include_str!("../../../../plugins/web-common/panel-ui/vite.runtime.ts");

#[test]
fn the_runtime_is_served_under_the_panels_origin_with_its_mime_types() {
    let script = resource(&format!("{RUNTIME_ORIGIN}panel-runtime.js")).expect("the script");
    assert_eq!(script.mime, "text/javascript");
    assert_eq!(
        script.mime,
        crate::shell::mime_type(Path::new("panel-runtime.js"))
    );
    assert!(!script.bytes().is_empty());
    let styles = resource(&format!("{RUNTIME_ORIGIN}panel-runtime.css?v=1#x")).expect("the styles");
    assert_eq!(styles.mime, "text/css");
    assert!(!styles.bytes().is_empty());
    assert!(RUNTIME_ORIGIN.starts_with(PANEL_ORIGIN));
}

#[test]
fn nothing_else_is_served_from_the_runtime_folder() {
    for url in [
        RUNTIME_ORIGIN.to_owned(),
        format!("{RUNTIME_ORIGIN}THIRD-PARTY-LICENSES.txt"),
        format!("{RUNTIME_ORIGIN}../hello-panel/panel/index.html"),
        format!("{RUNTIME_ORIGIN}dist/panel-runtime.js"),
        format!("{PANEL_ORIGIN}_runtime/0/panel-runtime.js"),
        format!("{PANEL_ORIGIN}_runtime/2/panel-runtime.js"),
        format!("{PANEL_ORIGIN}_runtime/1panel-runtime.js"),
    ] {
        assert!(runtime_file(&url).is_none(), "{url}");
    }
}

/// No plugin can shadow the runtime: its folder is not a plugin id.
#[test]
fn the_runtime_folder_is_no_plugin_id() {
    let folder = RUNTIME_ORIGIN
        .strip_prefix(PANEL_ORIGIN)
        .and_then(|rest| rest.split('/').next())
        .expect("a folder");
    assert_eq!(folder, "_runtime");
    assert!(!valid_plugin_id(folder));
}

/// The app serves the ABI the panels are built against, and the script it carries is that ABI's.
#[test]
fn the_abi_is_the_panel_builds() {
    assert!(
        VITE_RUNTIME.contains(&format!("export const RUNTIME_ABI = {RUNTIME_ABI};")),
        "vite.runtime.ts names another ABI"
    );
    assert_eq!(
        RUNTIME_ORIGIN,
        format!("{PANEL_ORIGIN}_runtime/{RUNTIME_ABI}/")
    );
    let script = String::from_utf8_lossy(SCRIPT);
    assert!(script.contains("__rbPanelRuntime"), "the runtime's global");
    assert!(
        script.contains(&format!("abi:{RUNTIME_ABI}")),
        "the runtime's ABI"
    );
}

/// The runtime's files are the app's own, read in place: never a copy per request.
#[test]
fn a_runtime_file_is_the_same_each_time() {
    let url = format!("{RUNTIME_ORIGIN}panel-runtime.js");
    let first = runtime_file(&url).expect("the script");
    let second = runtime_file(&url).expect("the script");
    assert!(std::ptr::eq(first, second));
    assert_eq!(first.bytes(), SCRIPT);
}
