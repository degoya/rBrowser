use super::*;
use crate::cef_runtime::layout::{FRAMEWORK, FRAMEWORK_BINARY};
use crate::cef_runtime::macho::{Arch, CPU_TYPE_X86_64};
use crate::cef_runtime::test_support::{
    PINNED, distribution, flat, header, mac_arm64, mac_distribution, write,
};

const MAC: Platform = Platform::MacOs(Arch::Arm64);

#[test]
fn the_version_is_the_cef_version_define_only() {
    assert_eq!(parse_version(&header(PINNED)).as_deref(), Some(PINNED));
    assert_eq!(
        parse_version("  #define   CEF_VERSION   \"1.2.3\"  \n").as_deref(),
        Some("1.2.3")
    );
    assert_eq!(parse_version("#define CEF_VERSION_MAJOR 158\n"), None);
    assert_eq!(parse_version("#define CEF_VERSION 158\n"), None);
    assert_eq!(parse_version(""), None);
    let long = format!("#define CEF_VERSION \"{}\"", "9".repeat(500));
    assert_eq!(parse_version(&long), None, "no endless text into a notice");
}

#[test]
fn a_windows_distribution_of_the_pinned_version_passes() {
    let dir = tempfile::tempdir().expect("temp dir");
    distribution(dir.path(), PINNED);
    let found = check(dir.path(), PINNED, Platform::Windows).expect("passes");
    assert_eq!(found.version, PINNED);
    assert_eq!(found.library, dir.path().join("Release").join("libcef.dll"));
    assert_eq!(found.framework, None);
    assert_eq!(
        found.locate("locales/en-US.pak"),
        Some(dir.path().join("Resources").join("locales/en-US.pak"))
    );
}

#[test]
fn the_flat_layout_of_the_cef_cache_passes_too() {
    let dir = tempfile::tempdir().expect("temp dir");
    flat(dir.path(), PINNED);
    let found = check(dir.path(), PINNED, Platform::Windows).expect("passes");
    assert_eq!(found.library, dir.path().join("libcef.dll"));
}

#[test]
fn another_version_names_what_it_found() {
    let dir = tempfile::tempdir().expect("temp dir");
    distribution(dir.path(), "157.0.1+gabcdef0+chromium-157.0.7000.10");
    assert_eq!(
        check(dir.path(), PINNED, Platform::Windows),
        Err(Problem::Version {
            found: "157.0.1+gabcdef0+chromium-157.0.7000.10".to_owned()
        })
    );
}

#[test]
fn a_missing_file_is_named() {
    let dir = tempfile::tempdir().expect("temp dir");
    distribution(dir.path(), PINNED);
    std::fs::remove_file(dir.path().join("Release/chrome_elf.dll")).expect("removed");
    assert_eq!(
        check(dir.path(), PINNED, Platform::Windows),
        Err(Problem::Missing {
            file: "chrome_elf.dll".to_owned()
        })
    );
    std::fs::remove_file(dir.path().join("Resources/locales/en-US.pak")).expect("removed");
    assert!(matches!(
        check(dir.path(), PINNED, Platform::Windows),
        Err(Problem::Missing { .. })
    ));
}

#[test]
fn without_the_header_or_a_folder_there_is_no_runtime() {
    let dir = tempfile::tempdir().expect("temp dir");
    distribution(dir.path(), PINNED);
    std::fs::remove_file(dir.path().join("include/cef_version.h")).expect("removed");
    assert_eq!(
        check(dir.path(), PINNED, Platform::Windows),
        Err(Problem::NoVersion)
    );
    assert_eq!(
        check(&dir.path().join("nowhere"), PINNED, Platform::Windows),
        Err(Problem::NotAFolder)
    );
    let file = dir.path().join("file.txt");
    write(&file, "x");
    assert_eq!(
        check(&file, PINNED, Platform::Windows),
        Err(Problem::NotAFolder)
    );
}

#[test]
fn a_mac_framework_for_this_architecture_passes() {
    let dir = tempfile::tempdir().expect("temp dir");
    mac_arm64(dir.path(), PINNED);
    let found = check(dir.path(), PINNED, MAC).expect("passes");
    let framework = dir.path().join("Release").join(FRAMEWORK);
    assert_eq!(found.library, framework.join(FRAMEWORK_BINARY));
    assert_eq!(found.framework, Some(framework));
}

#[test]
fn a_mac_framework_for_another_architecture_names_both() {
    let dir = tempfile::tempdir().expect("temp dir");
    mac_distribution(dir.path(), PINNED, CPU_TYPE_X86_64);
    assert_eq!(
        check(dir.path(), PINNED, MAC),
        Err(Problem::Architecture {
            found: "x86_64".to_owned(),
            running: "arm64".to_owned(),
        })
    );
    write(
        &dir.path()
            .join("Release")
            .join(FRAMEWORK)
            .join(FRAMEWORK_BINARY),
        "no Mach-O",
    );
    assert_eq!(
        check(dir.path(), PINNED, MAC),
        Err(Problem::Architecture {
            found: "unknown".to_owned(),
            running: "arm64".to_owned(),
        })
    );
}

#[test]
fn a_mac_distribution_without_its_framework_or_a_file_is_refused() {
    let dir = tempfile::tempdir().expect("temp dir");
    distribution(dir.path(), PINNED);
    assert_eq!(
        check(dir.path(), PINNED, MAC),
        Err(Problem::Missing {
            file: FRAMEWORK.to_owned()
        })
    );
    let mac = tempfile::tempdir().expect("temp dir");
    mac_arm64(mac.path(), PINNED);
    std::fs::remove_file(
        mac.path()
            .join("Release")
            .join(FRAMEWORK)
            .join("Libraries/libEGL.dylib"),
    )
    .expect("removed");
    assert_eq!(
        check(mac.path(), PINNED, MAC),
        Err(Problem::Missing {
            file: "Libraries/libEGL.dylib".to_owned()
        })
    );
}
