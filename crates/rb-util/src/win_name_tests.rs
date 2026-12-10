use super::*;

#[test]
fn a_segment_folds_as_windows_reads_it() {
    assert_eq!(folded(".GIT"), ".git");
    assert_eq!(folded(".rbrowser."), ".rbrowser");
    assert_eq!(folded(".Rbrowser. . "), ".rbrowser");
    assert_eq!(folded("..."), "");
    assert_eq!(folded("data.json"), "data.json");
}

#[test]
fn a_tilde_and_a_digit_may_be_a_short_name() {
    for short in ["GIT~1", "RBROWS~1", "config~12.jso", "a~1~b"] {
        assert!(is_short_name(short), "{short}");
    }
    for long in ["~", "a~b", "file~", "plain", ".git"] {
        assert!(!is_short_name(long), "{long}");
    }
}

#[test]
fn every_device_windows_reserves_is_one_in_any_case_and_with_any_extension() {
    for device in [
        "CON", "prn", "Aux", "nul", "COM0", "com1", "com9", "LPT0", "lpt1", "Lpt9", "CONIN$",
        "conout$",
    ] {
        assert!(is_device_name(device), "{device}");
        assert!(is_device_name(&format!("{device}.txt")), "{device}.txt");
        assert!(
            is_device_name(&format!("{device}.spec.ts")),
            "{device}.spec.ts"
        );
    }
    // The superscript ports, and a stem with trailing spaces Windows drops (`CON .txt`).
    for device in [
        "com\u{b9}",
        "COM\u{b2}",
        "lpt\u{b3}",
        "con .txt",
        "nul  ",
        "aux.",
    ] {
        assert!(is_device_name(device), "{device:?}");
    }
    for fine in [
        "",
        "console",
        "com10",
        "lpt",
        "com",
        "nul-2",
        "conx",
        "xcon",
        ".con",
        "con-1.txt",
        "com\u{b4}",
    ] {
        assert!(!is_device_name(fine), "{fine:?}");
    }
}

#[test]
fn a_file_name_is_one_plain_segment_windows_keeps_as_it_is() {
    for fine in ["flow.spec.ts", "login.side", "a", "Login_2-b.json", "x.y.z"] {
        assert!(valid_file_name(fine), "{fine}");
    }
    assert!(valid_file_name(&"x".repeat(MAX_FILE_NAME)));
    for bad in [
        "",
        ".",
        "..",
        ".hidden",
        "x.ts.",
        "a/b.ts",
        "../b.ts",
        "x\\y.ts",
        "c:x.ts",
        "a b.ts",
        "tab\t.ts",
        "GIT~1",
        "caf\u{e9}.ts",
        "CON",
        "nul.spec.ts",
        "com1.ts",
        "lpt0",
    ] {
        assert!(!valid_file_name(bad), "{bad:?}");
    }
    assert!(!valid_file_name(&"x".repeat(MAX_FILE_NAME + 1)));
}

#[test]
fn a_distribution_name_is_what_wsl_accepts_and_every_real_one_passes() {
    for real in [
        "Ubuntu",
        "Ubuntu-24.04",
        "Ubuntu-22.04",
        "Debian",
        "kali-linux",
        "openSUSE-Tumbleweed",
        "SUSE-Linux-Enterprise-15-SP6",
        "OracleLinux_9_1",
        "AlmaLinux-9",
        "FedoraLinux-42",
        "archlinux",
        "NixOS",
        "docker-desktop",
        "docker-desktop-data",
        "podman-machine-default",
        "my_distro",
        "a",
        ".hidden",
    ] {
        assert!(valid_distro(real), "{real}");
    }
    assert!(valid_distro(&"x".repeat(MAX_DISTRO)));
    for bad in [
        "",
        ".",
        "..",
        "...",
        "a b",
        "a\\b",
        "..\\x",
        "a/b",
        "a:b",
        "a*b",
        "a?b",
        "a\"b",
        "a<b",
        "a|b",
        "a\u{0}b",
        "tab\t",
        "Ubunt\u{fc}",
        "-x/y",
    ] {
        assert!(!valid_distro(bad), "{bad:?}");
    }
    assert!(!valid_distro(&"x".repeat(MAX_DISTRO + 1)));
}
