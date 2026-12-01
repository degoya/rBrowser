//! The fake CEF distributions of the own runtime's tests (RB-100-11).

use std::path::Path;

use super::layout::{FRAMEWORK, FRAMEWORK_BINARY, MACOS, WINDOWS};
use super::macho::CPU_TYPE_ARM64;

pub(crate) const PINNED: &str = "158.0.6+g23f1736+chromium-158.0.8127.89";

pub(crate) fn header(version: &str) -> String {
    format!(
        "#ifndef CEF_INCLUDE_CEF_VERSION_H_\n#define CEF_INCLUDE_CEF_VERSION_H_\n\n\
         #define CEF_VERSION \"{version}\"\n#define CEF_VERSION_MAJOR 158\n\
         #define CEF_COMMIT_HASH \"23f1736e2d5e65155607a588e09ab3efd254dd38\"\n"
    )
}

pub(crate) fn write(path: &Path, text: &str) {
    write_bytes(path, text.as_bytes());
}

pub(crate) fn write_bytes(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("folder");
    }
    std::fs::write(path, bytes).expect("file");
}

/// A Windows distribution as `automate-git.py` makes it: the binaries in `Release/`, the data in
/// `Resources/`.
pub(crate) fn distribution(root: &Path, version: &str) {
    write(&root.join("include/cef_version.h"), &header(version));
    for file in WINDOWS.required {
        let folder = if file.ends_with(".pak") || *file == "icudtl.dat" {
            "Resources"
        } else {
            "Release"
        };
        write(&root.join(folder).join(file), file);
    }
}

/// The Windows layout the `cef` crate extracts into the CEF cache: every file in the folder.
pub(crate) fn flat(root: &Path, version: &str) {
    write(&root.join("include/cef_version.h"), &header(version));
    for file in WINDOWS.required {
        write(&root.join(file), file);
    }
}

/// A macOS distribution: the framework in `Release/`, its binary a thin Mach-O of `cputype`.
pub(crate) fn mac_distribution(root: &Path, version: &str, cputype: u32) {
    write(&root.join("include/cef_version.h"), &header(version));
    let framework = root.join("Release").join(FRAMEWORK);
    for file in MACOS.required {
        write(&framework.join(file), file);
    }
    let mut binary = Vec::new();
    binary.extend_from_slice(&0xfeed_facf_u32.to_le_bytes());
    binary.extend_from_slice(&cputype.to_le_bytes());
    binary.extend_from_slice(&[0; 24]);
    write_bytes(&framework.join(FRAMEWORK_BINARY), &binary);
}

/// [`mac_distribution`] for Apple silicon.
pub(crate) fn mac_arm64(root: &Path, version: &str) {
    mac_distribution(root, version, CPU_TYPE_ARM64);
}
