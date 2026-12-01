//! The layout of a CEF distribution per platform (RB-100-11): which files the runtime needs,
//! where they lie, which library the person confirms and what the copy takes. Data only, so a
//! platform adds its entry here and the check ([`super::check`]) and the copy plans
//! ([`super::copy`], [`super::copy_bundle`]) follow.
//!
//! The copy takes exactly these files - the required ones, the optional ones that exist and the
//! language packs whose names are a locale's ([`locale_pack`]) - never "every `*.dll`": a DLL
//! planted beside the runtime (`version.dll`) never travels into the copy. The program's own
//! executable and library come from the installation, never from the distribution: the copy
//! runs rBrowser's `rbrowser.exe` (the same pinned bootstrap, with rBrowser's icon and version).
//!
//! | Platform | The `cef` crate's folder | Files |
//! | --- | --- | --- |
//! | Windows x64 | `cef_windows_x86_64` | `Release/` + `Resources/` (automate-git), or flat (the CEF cache) |
//! | macOS | `cef_macos_arm64`, `cef_macos_x86_64` | `Chromium Embedded Framework.framework` in `Release/` or the folder |
//! | Linux x64 | `cef_linux_x86_64` | `Release/` + `Resources/`, or flat |

use super::macho::Arch;

/// The macOS framework (`RB_MACOS_FRAMEWORK` of `scripts/lib/macos-bundle.sh`).
pub const FRAMEWORK: &str = "Chromium Embedded Framework.framework";
/// The framework's binary, the library the person confirms on macOS.
pub const FRAMEWORK_BINARY: &str = "Chromium Embedded Framework";

/// A platform an own runtime is checked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// Windows x64, the sandboxed layout of ADR 0001.
    Windows,
    /// macOS on the architecture given.
    MacOs(Arch),
    /// Linux x64 (RB-097-05).
    Linux,
}

impl Platform {
    /// The layout of this platform's distribution.
    #[must_use]
    pub const fn layout(self) -> &'static Layout {
        match self {
            Self::Windows => &WINDOWS,
            Self::MacOs(_) => &MACOS,
            Self::Linux => &LINUX,
        }
    }
}

/// Where a platform's language packs lie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locales {
    /// `<folder>/<locale>.pak` (Windows, Linux: `locales/en-US.pak`).
    Packs(&'static str),
    /// `<folder>/<locale>.lproj/locale.pak` inside the framework (macOS: `Resources/en.lproj`).
    Lproj(&'static str),
}

/// Where a platform's runtime lies in a distribution and what the copy takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The framework folder the files lie in (macOS); `None` for `Release/`, `Resources/` and the
    /// folder itself.
    pub framework: Option<&'static str>,
    /// The library the person confirms (shown with its SHA-256).
    pub library: &'static str,
    /// The files the runtime needs, relative to the framework or to the folders searched; the
    /// copy takes each.
    pub required: &'static [&'static str],
    /// Files the copy takes when the distribution has them.
    pub optional: &'static [&'static str],
    /// The language packs.
    pub locales: Locales,
    /// The program's own files from the installation that must lie beside the library (flat
    /// layouts); the first [`Layout::program_required`] of them must exist.
    pub program_files: &'static [&'static str],
    /// How many of [`Layout::program_files`] are required.
    pub program_required: usize,
    /// The copy's executable, relative to its folder (flat layouts).
    pub copy_exe: &'static str,
}

/// Windows x64: `rb_stage_app` (`scripts/lib/cef.sh`), `packaging/windows/package-content.txt`.
/// `bootstrap.exe` is not taken: the copy runs the installation's `rbrowser.exe`.
pub const WINDOWS: Layout = Layout {
    framework: None,
    library: "libcef.dll",
    required: &[
        "libcef.dll",
        "chrome_elf.dll",
        "d3dcompiler_47.dll",
        "dxcompiler.dll",
        "vk_swiftshader.dll",
        "vk_swiftshader_icd.json",
        "vulkan-1.dll",
        "v8_context_snapshot.bin",
        "icudtl.dat",
        "resources.pak",
        "chrome_100_percent.pak",
        "chrome_200_percent.pak",
        "locales/en-US.pak",
    ],
    optional: &["dxil.dll"],
    locales: Locales::Packs("locales"),
    program_files: &[
        "rbrowser.exe",
        "rbrowser.dll",
        "rbrowser.pdb",
        "crash_reporter.cfg",
    ],
    program_required: 2,
    copy_exe: "rbrowser.exe",
};

/// macOS: `rb_macos_stage` (`scripts/lib/macos-bundle.sh`); the copy is a whole bundle
/// ([`super::copy_bundle`]) with the program's files of the installed bundle.
pub const MACOS: Layout = Layout {
    framework: Some(FRAMEWORK),
    library: FRAMEWORK_BINARY,
    required: &[
        FRAMEWORK_BINARY,
        "Resources/icudtl.dat",
        "Resources/resources.pak",
        "Resources/chrome_100_percent.pak",
        "Resources/chrome_200_percent.pak",
        "Resources/en.lproj/locale.pak",
        "Libraries/libEGL.dylib",
        "Libraries/libGLESv2.dylib",
    ],
    optional: &[
        "Resources/Info.plist",
        "Resources/v8_context_snapshot.arm64.bin",
        "Resources/v8_context_snapshot.x86_64.bin",
        "Resources/gpu_shader_cache.bin",
        "Libraries/libvk_swiftshader.dylib",
        "Libraries/vk_swiftshader_icd.json",
    ],
    locales: Locales::Lproj("Resources"),
    program_files: &[],
    program_required: 0,
    copy_exe: "",
};

/// Linux x64: `rb_stage_app_linux` (`scripts/lib/cef.sh`). The copy runs the program's `rbrowser`
/// beside `libcef.so` (RUNPATH `$ORIGIN`), with the crash reporter's settings, which Crashpad
/// reads beside the executable. `chrome-sandbox` stays out: a copy in the user's folder can never
/// be root's and setuid, so it runs only with the user namespaces' sandbox.
pub const LINUX: Layout = Layout {
    framework: None,
    library: "libcef.so",
    required: &[
        "libcef.so",
        "libvk_swiftshader.so",
        "libvulkan.so.1",
        "vk_swiftshader_icd.json",
        "icudtl.dat",
        "resources.pak",
        "chrome_100_percent.pak",
        "chrome_200_percent.pak",
        "v8_context_snapshot.bin",
        "locales/en-US.pak",
    ],
    optional: &["libEGL.so", "libGLESv2.so"],
    locales: Locales::Packs("locales"),
    program_files: &["rbrowser", "crash_reporter.cfg"],
    program_required: 1,
    copy_exe: "rbrowser",
};

/// Whether `name` is a language pack's file name of `locales`: `en-US.pak`, `es-419.pak`,
/// `de_FEMININE.pak` (Windows, Linux) or the folder `en.lproj`, `pt_BR.lproj` (macOS) - letters,
/// digits, `-` and `_` only, never a path or another extension.
#[must_use]
pub fn locale_pack(name: &str, locales: Locales) -> bool {
    let stem = match locales {
        Locales::Packs(_) => name.strip_suffix(".pak"),
        Locales::Lproj(_) => name.strip_suffix(".lproj"),
    };
    stem.is_some_and(|stem| {
        (2..=32).contains(&stem.len())
            && stem
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
            && stem.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
    })
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
