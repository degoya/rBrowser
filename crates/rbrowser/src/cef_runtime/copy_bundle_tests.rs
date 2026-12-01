use std::path::{Path, PathBuf};

use super::*;
use crate::cef_runtime::check::check;
use crate::cef_runtime::layout::{FRAMEWORK, Platform};
use crate::cef_runtime::macho::Arch;
use crate::cef_runtime::test_support::{PINNED, mac_arm64, write};

/// An installed bundle as `rb_macos_stage` makes it; its executable.
fn bundle(app: &Path) -> PathBuf {
    let contents = app.join("Contents");
    write(&contents.join("Info.plist"), "<plist/>");
    write(&contents.join("MacOS/rbrowser"), "rbrowser");
    write(&contents.join("MacOS/rbrowser-mcp"), "bridge");
    write(&contents.join("_CodeSignature/CodeResources"), "seal");
    write(
        &contents
            .join("Frameworks")
            .join(FRAMEWORK)
            .join("Chromium Embedded Framework"),
        "bundled framework",
    );
    for suffix in ["", " (GPU)", " (Renderer)", " (Plugin)", " (Alerts)"] {
        let helper = contents.join(format!("Frameworks/rbrowser Helper{suffix}.app/Contents"));
        write(&helper.join("Info.plist"), "<plist/>");
        write(
            &helper.join(format!("MacOS/rbrowser Helper{suffix}")),
            "helper",
        );
        write(&helper.join("_CodeSignature/CodeResources"), "seal");
    }
    write(&contents.join("Resources/rbrowser.icns"), "icon");
    write(&contents.join("Resources/ui/index.html"), "<html>");
    write(&contents.join("Resources/node/bin/node"), "node");
    contents.join("MacOS/rbrowser")
}

fn paths(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|item| item.to.to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn the_bundle_of_an_executable_is_three_folders_up() {
    assert_eq!(
        bundle_of(Path::new(
            "/Applications/rBrowser.app/Contents/MacOS/rbrowser"
        )),
        Some(PathBuf::from("/Applications/rBrowser.app"))
    );
    assert_eq!(bundle_of(Path::new("/usr/local/bin/rbrowser")), None);
}

#[test]
fn the_copy_keeps_the_program_and_its_helpers_and_takes_the_persons_framework() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("cef");
    mac_arm64(&source, PINNED);
    write(
        &source
            .join("Release")
            .join(FRAMEWORK)
            .join("Libraries/libplanted.dylib"),
        "planted",
    );
    let program = bundle(&dir.path().join("Applications/rBrowser.app"));
    let found = check(&source, PINNED, Platform::MacOs(Arch::Arm64)).expect("passes");
    let plan = plan(&found, &program).expect("planned");
    assert_eq!(
        plan.runtime_into,
        Path::new("rBrowser.app/Contents/Frameworks").join(FRAMEWORK)
    );
    assert_eq!(plan.exe, Path::new("rBrowser.app/Contents/MacOS/rbrowser"));
    let program_paths = paths(&plan.program);
    for wanted in [
        "rBrowser.app/Contents/Info.plist",
        "rBrowser.app/Contents/MacOS/rbrowser",
        "rBrowser.app/Contents/Frameworks/rbrowser Helper (GPU).app/Contents/MacOS/rbrowser Helper (GPU)",
        "rBrowser.app/Contents/Frameworks/rbrowser Helper.app/Contents/Info.plist",
        "rBrowser.app/Contents/Resources/rbrowser.icns",
    ] {
        assert!(
            program_paths.contains(&wanted.to_owned()),
            "{wanted} in {program_paths:?}"
        );
    }
    for unwanted in [
        "_CodeSignature",
        "Resources/ui",
        "Resources/node",
        "rbrowser-mcp",
        FRAMEWORK,
    ] {
        assert!(
            !program_paths.iter().any(|path| path.contains(unwanted)),
            "{unwanted} in {program_paths:?}"
        );
    }
    let runtime_paths = paths(&plan.runtime);
    for wanted in [
        "Chromium Embedded Framework",
        "Libraries/libEGL.dylib",
        "Resources/en.lproj/locale.pak",
    ] {
        assert!(
            runtime_paths.contains(&wanted.to_owned()),
            "{wanted} in {runtime_paths:?}"
        );
    }
    assert!(
        !runtime_paths.iter().any(|path| path.contains("libplanted")),
        "a planted library never travels"
    );
    let binary = plan
        .runtime
        .iter()
        .find(|item| item.to == Path::new("Chromium Embedded Framework"))
        .expect("the framework's binary");
    assert_eq!(
        binary.from, found.library,
        "the person's framework, never the bundled one"
    );
}

#[test]
fn the_tools_are_the_systems_and_touch_the_copy_only() {
    let bundle = Path::new("/local/cef-runtime/x.staging/rBrowser.app");
    let args = |command: &Command| -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    };
    let sign = codesign_command(bundle);
    assert_eq!(sign.get_program(), CODESIGN);
    assert_eq!(
        args(&sign),
        [
            "--force",
            "--deep",
            "--sign",
            "-",
            "/local/cef-runtime/x.staging/rBrowser.app"
        ]
    );
    let clear = unquarantine_command(bundle);
    assert_eq!(clear.get_program(), XATTR);
    assert_eq!(
        args(&clear),
        [
            "-d",
            "-r",
            QUARANTINE,
            "/local/cef-runtime/x.staging/rBrowser.app"
        ]
    );
}
