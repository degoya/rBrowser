use super::*;

#[test]
fn a_language_pack_has_a_locales_name_and_nothing_else() {
    let packs = Locales::Packs("locales");
    for name in ["en-US.pak", "es-419.pak", "de_FEMININE.pak", "fil.pak"] {
        assert!(locale_pack(name, packs), "{name}");
    }
    for name in [
        "version.dll",
        "en-US.dll",
        ".pak",
        "../x.pak",
        "a b.pak",
        "e.pak",
        "1x.pak",
    ] {
        assert!(!locale_pack(name, packs), "{name}");
    }
    let lproj = Locales::Lproj("Resources");
    assert!(locale_pack("pt_BR.lproj", lproj));
    assert!(!locale_pack("pt_BR.pak", lproj));
}

#[test]
fn no_layout_takes_a_bootstrap_or_the_setuid_helper() {
    for layout in [&WINDOWS, &MACOS, &LINUX] {
        for file in layout.required.iter().chain(layout.optional) {
            assert!(!file.ends_with(".exe"), "{file}");
            assert_ne!(*file, "chrome-sandbox");
        }
    }
    assert_eq!(WINDOWS.program_files.first(), Some(&"rbrowser.exe"));
    assert_eq!(WINDOWS.copy_exe, "rbrowser.exe");
    assert_eq!(LINUX.program_files.first(), Some(&"rbrowser"));
    assert!(WINDOWS.program_required <= WINDOWS.program_files.len());
    assert!(LINUX.program_required <= LINUX.program_files.len());
}
