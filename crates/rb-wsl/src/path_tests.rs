use super::*;

fn ubuntu() -> Translator {
    Translator::new("Ubuntu").expect("a valid name")
}

#[test]
fn windows_to_linux_cases() {
    let t = ubuntu();
    let cases: &[(&str, &str)] = &[
        (r"\\wsl.localhost\Ubuntu\home\u\app", "/home/u/app"),
        (r"\\wsl$\Ubuntu\home\u\app", "/home/u/app"),
        (r"\\WSL.LOCALHOST\ubuntu\home\u\app", "/home/u/app"),
        (r"\\wsl$\UBUNTU\srv", "/srv"),
        (r"\\wsl.localhost\Ubuntu", "/"),
        (r"\\wsl.localhost\Ubuntu\", "/"),
        (r"\\wsl.localhost\Ubuntu\home\u\app\", "/home/u/app"),
        (r"\\?\UNC\wsl.localhost\Ubuntu\home\u", "/home/u"),
        ("//wsl.localhost/Ubuntu/home/u", "/home/u"),
        (r"\\wsl.localhost\Ubuntu\home\u\my app", "/home/u/my app"),
        (
            "\\\\wsl.localhost\\Ubuntu\\home\\j\u{fc}rgen\\\u{dc}bung",
            "/home/j\u{fc}rgen/\u{dc}bung",
        ),
        (r"\\wsl.localhost\Ubuntu\home\u\.\app", "/home/u/app"),
        (r"\\wsl.localhost\Ubuntu\home\u\a#b (1)", "/home/u/a#b (1)"),
        (r"C:\Users\Me\site", "/mnt/c/Users/Me/site"),
        (r"c:\Users\Me", "/mnt/c/Users/Me"),
        ("D:/work/My Site", "/mnt/d/work/My Site"),
        (r"C:\", "/mnt/c"),
        ("C:", "/mnt/c"),
        (r"\\?\C:\long\path", "/mnt/c/long/path"),
        ("E:\\\u{c4}rger\\na\u{ef}ve", "/mnt/e/\u{c4}rger/na\u{ef}ve"),
    ];
    for (windows, linux) in cases {
        assert_eq!(t.to_linux(windows).as_deref(), Ok(*linux), "{windows}");
    }
}

#[test]
fn another_mount_root() {
    let t = ubuntu().with_mount_root("/");
    assert_eq!(t.to_linux(r"C:\Users").as_deref(), Ok("/c/Users"));
    assert_eq!(
        t.to_linux(r"\\wsl.localhost\Ubuntu\home\u").as_deref(),
        Ok("/home/u")
    );
    let t = ubuntu().with_mount_root("/windows/");
    assert_eq!(t.to_linux(r"C:\x").as_deref(), Ok("/windows/c/x"));
    // A root that is not a plain absolute path counts as `/mnt`.
    let t = ubuntu().with_mount_root("../x");
    assert_eq!(t.to_linux(r"C:\x").as_deref(), Ok("/mnt/c/x"));
}

#[test]
fn a_distribution_name_with_dots_and_dashes() {
    let t = Translator::new("Ubuntu-24.04").expect("valid");
    assert_eq!(
        t.to_linux(r"\\wsl$\ubuntu-24.04\srv").as_deref(),
        Ok("/srv")
    );
}

#[test]
fn what_has_no_path_on_the_other_side() {
    let t = ubuntu();
    assert_eq!(
        t.to_linux(r"\\wsl.localhost\Debian\home"),
        Err(PathError::OtherDistro {
            expected: "Ubuntu".into(),
            found: "Debian".into()
        })
    );
    assert_eq!(
        t.to_linux(r"\\server\share\x"),
        Err(PathError::NetworkShare)
    );
    assert_eq!(
        t.to_linux(r"\\?\UNC\server\share"),
        Err(PathError::NetworkShare)
    );
    assert_eq!(t.to_linux(r"C:relative"), Err(PathError::NotAbsolute));
    assert_eq!(t.to_linux(r"relative\x"), Err(PathError::NotAbsolute));
    assert_eq!(t.to_linux(""), Err(PathError::NotAbsolute));
}

#[test]
fn parent_components_are_refused_both_ways() {
    let t = ubuntu();
    assert_eq!(
        t.to_linux(r"\\wsl.localhost\Ubuntu\home\..\etc"),
        Err(PathError::ParentComponent)
    );
    assert_eq!(t.to_linux(r"C:\a\..\b"), Err(PathError::ParentComponent));
    assert_eq!(
        unc_path("Ubuntu", "/home/../etc", UncHost::Localhost),
        Err(PathError::ParentComponent)
    );
}

#[test]
fn parse_unc_names_the_distribution() {
    assert_eq!(
        parse_unc(r"\\wsl$\Ubuntu-22.04\home\u"),
        Ok(WslPath {
            distro: "Ubuntu-22.04".into(),
            linux_path: "/home/u".into()
        })
    );
    assert_eq!(parse_unc(r"C:\x"), Err(PathError::NotWsl));
    assert_eq!(
        parse_unc(r"\\wsl.localhost\"),
        Err(PathError::InvalidDistro(String::new()))
    );
    assert_eq!(
        parse_unc(r"\\wsl.localhost\a:b\x"),
        Err(PathError::InvalidDistro("a:b".into()))
    );
    assert!(is_wsl_unc(r"\\WSL$\x"));
    assert!(!is_wsl_unc(r"\\wslhost\x"));
}

#[test]
fn unc_path_and_its_refusals() {
    assert_eq!(
        unc_path("Ubuntu", "/home/u", UncHost::Localhost).as_deref(),
        Ok(r"\\wsl.localhost\Ubuntu\home\u")
    );
    assert_eq!(
        unc_path("Ubuntu", "/etc/wsl.conf", UncHost::Legacy).as_deref(),
        Ok(r"\\wsl$\Ubuntu\etc\wsl.conf")
    );
    assert_eq!(
        unc_path("Ubuntu", "home/u", UncHost::Localhost),
        Err(PathError::NotAbsolute)
    );
    assert_eq!(
        unc_path("Ubuntu", r"/home/a\b", UncHost::Localhost),
        Err(PathError::Backslash)
    );
    assert_eq!(
        unc_path("Bad/Name", "/", UncHost::Localhost),
        Err(PathError::InvalidDistro("Bad/Name".into()))
    );
    assert!(Translator::new("..").is_err());
    assert!(Translator::new("").is_err());
    assert!(Translator::new("a*b").is_err());
}

#[test]
fn every_error_has_a_key_under_wsl_error_path() {
    let errors = [
        PathError::NotWsl,
        PathError::InvalidDistro("x".into()),
        PathError::NotAbsolute,
        PathError::ParentComponent,
        PathError::Backslash,
        PathError::NetworkShare,
        PathError::OtherDistro {
            expected: "a".into(),
            found: "b".into(),
        },
    ];
    for error in errors {
        assert!(error.i18n_key().starts_with("wsl.error.path."), "{error}");
    }
}

#[test]
fn normalized_linux_paths() {
    assert_eq!(
        normalize_linux("//opt/./rb//bin/").as_deref(),
        Ok("/opt/rb/bin")
    );
    assert_eq!(normalize_linux("/").as_deref(), Ok("/"));
    assert_eq!(normalize_linux("opt"), Err(PathError::NotAbsolute));
    assert_eq!(
        normalize_linux("/opt/../etc"),
        Err(PathError::ParentComponent)
    );
}

/// RB-100-37: the same table in `rb-wsl` and `rb-mcp-bridge`, so a distribution name is valid in
/// both or in neither.
#[test]
fn a_distribution_name_is_valid_here_as_in_the_other_crate() {
    let valid = [
        "Ubuntu",
        "Ubuntu-24.04",
        "kali-linux",
        "OracleLinux_9_1",
        "a",
        ".x",
    ];
    let refused = [
        "",
        ".",
        "..",
        "a b",
        "a:b",
        "a/b",
        "a\\b",
        "a*b",
        "Ubunt\u{fc}",
        "a\u{0}b",
    ];
    for name in valid {
        assert!(valid_distro(name), "{name}");
    }
    for name in refused {
        assert!(!valid_distro(name), "{name:?}");
    }
    assert!(valid_distro(&"x".repeat(64)));
    assert!(!valid_distro(&"x".repeat(65)));
}
