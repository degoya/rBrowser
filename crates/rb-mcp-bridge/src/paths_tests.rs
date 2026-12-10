use std::cell::RefCell;

use super::*;
use crate::automount::root_through_shares;

/// [`translate_with`] for a distribution without `wsl.conf`: nothing read, `/mnt`.
fn under_mnt(text: &str, distro: Option<&str>) -> Result<String, PathError> {
    translate_with(text, true, distro, |distro| {
        root_through_shares(distro, |_| None)
    })
}

/// [`translate_with`] for a distribution whose automount root is `root`.
fn under(root: &str, text: &str) -> Result<String, PathError> {
    translate_with(text, true, Some("Ubuntu"), |distro| {
        assert_eq!(distro, "Ubuntu");
        root.to_owned()
    })
}

#[test]
fn a_linux_path_from_wsl_becomes_the_wsl_share() {
    assert_eq!(
        under_mnt("/home/u/app", Some("Ubuntu")).expect("translates"),
        "\\\\wsl.localhost\\Ubuntu\\home\\u\\app"
    );
    assert_eq!(
        under_mnt("/home/u/app/", Some("Ubuntu-24.04")).expect("translates"),
        "\\\\wsl.localhost\\Ubuntu-24.04\\home\\u\\app"
    );
}

/// Without `wsl.conf` the drives are under `/mnt`, as before RB-100-65.
#[test]
fn a_windows_drive_under_mnt_becomes_the_drive() {
    assert_eq!(
        under_mnt("/mnt/c/work/site", Some("Ubuntu")).expect("translates"),
        "C:\\work\\site"
    );
    assert_eq!(under_mnt("/mnt/d", None).expect("translates"), "D:\\");
    assert_eq!(translate("/mnt/d", true, None).expect("translates"), "D:\\");
}

/// RB-100-65: `[automount] root = /win/` puts drive `C:` at `/win/c`.
#[test]
fn a_drive_under_the_distributions_automount_root_becomes_the_drive() {
    let from_wsl_conf = translate_with("/win/c/Users/x/site", true, Some("Ubuntu"), |distro| {
        root_through_shares(distro, |_| Some("[automount]\nroot = /win/\n".to_owned()))
    });
    assert_eq!(from_wsl_conf.as_deref(), Ok("C:\\Users\\x\\site"));
    assert_eq!(
        under("/win/", "/win/c/Users/x/site").as_deref(),
        Ok("C:\\Users\\x\\site")
    );
    assert_eq!(under("/win", "/win/D/").as_deref(), Ok("D:\\"));
    // `/mnt` is a plain Linux folder there.
    assert_eq!(
        under("/win", "/mnt/c/x").as_deref(),
        Ok("\\\\wsl.localhost\\Ubuntu\\mnt\\c\\x")
    );
    assert_eq!(
        under("/my drives/win", "/my drives/win/e/a b").as_deref(),
        Ok("E:\\a b")
    );
}

/// RB-100-65: `root = /` puts drive `C:` at `/c`.
#[test]
fn a_drive_under_the_root_folder_becomes_the_drive() {
    assert_eq!(
        under("/", "/c/Users/x/site").as_deref(),
        Ok("C:\\Users\\x\\site")
    );
    assert_eq!(under("/", "/c").as_deref(), Ok("C:\\"));
    assert_eq!(
        under("/", "/home/u/app").as_deref(),
        Ok("\\\\wsl.localhost\\Ubuntu\\home\\u\\app")
    );
    assert_eq!(
        under("/", "/mnt/c/x").as_deref(),
        Ok("\\\\wsl.localhost\\Ubuntu\\mnt\\c\\x")
    );
}

/// The root is asked for the caller's distribution only, and only for a path that names a drive
/// letter somewhere: a plain Linux folder reads no `wsl.conf`.
#[test]
fn the_root_is_asked_only_when_a_drive_can_be_meant() {
    let asked = RefCell::new(Vec::new());
    let ask = |distro: &str| {
        asked.borrow_mut().push(distro.to_owned());
        "/win".to_owned()
    };
    assert_eq!(
        translate_with("/home/me/site", true, Some("Ubuntu"), ask).as_deref(),
        Ok("\\\\wsl.localhost\\Ubuntu\\home\\me\\site")
    );
    assert!(asked.borrow().is_empty());
    assert_eq!(
        translate_with("/win/c/x", true, Some("Ubuntu"), ask).as_deref(),
        Ok("C:\\x")
    );
    assert_eq!(*asked.borrow(), ["Ubuntu"]);
    // No distribution (or an invalid one): nothing to read, `/mnt` holds.
    let never = |_: &str| -> String { panic!("no distribution, nothing read") };
    assert_eq!(
        translate_with("/mnt/c/x", true, None, never).as_deref(),
        Ok("C:\\x")
    );
    assert_eq!(
        translate_with("/win/c/x", true, Some("a b"), never),
        Err(PathError::NoDistro)
    );
    assert_eq!(
        translate_with("C:\\x", true, Some("Ubuntu"), never).as_deref(),
        Ok("C:\\x")
    );
}

#[test]
fn a_linux_path_without_a_distribution_is_refused() {
    assert_eq!(under_mnt("/home/u/app", None), Err(PathError::NoDistro));
}

#[test]
fn windows_paths_and_other_platforms_stay_as_written() {
    for path in [
        "C:\\site",
        "\\\\wsl.localhost\\Ubuntu\\home\\u",
        "relative\\dir",
    ] {
        assert_eq!(translate(path, true, Some("Ubuntu")).as_deref(), Ok(path));
    }
    assert_eq!(
        translate("/home/u/app", false, None).as_deref(),
        Ok("/home/u/app")
    );
}

#[test]
fn the_distribution_comes_from_the_working_folder_on_the_share() {
    assert_eq!(
        distro_from_cwd("\\\\wsl.localhost\\Ubuntu\\home\\u").as_deref(),
        Some("Ubuntu")
    );
    assert_eq!(
        distro_from_cwd("\\\\wsl$\\Debian\\tmp").as_deref(),
        Some("Debian")
    );
    assert_eq!(
        distro_from_cwd("\\\\?\\UNC\\wsl.localhost\\Arch\\").as_deref(),
        Some("Arch")
    );
    assert_eq!(distro_from_cwd("C:\\Users\\u"), None);
    assert_eq!(distro_from_cwd("\\\\wsl.localhost\\bad name\\x"), None);
}

#[test]
fn a_distribution_name_is_checked() {
    assert!(valid_distro("Ubuntu-24.04"));
    assert!(valid_distro("my_distro"));
    assert!(!valid_distro(""));
    assert!(!valid_distro("a\\b"));
    assert!(!valid_distro("..\\x"));
    assert!(!valid_distro(&"x".repeat(65)));
}

#[test]
fn a_relative_folder_is_made_absolute_against_the_working_folder() {
    let cwd = std::env::temp_dir().join("rb-cwd");
    assert_eq!(absolute(Path::new("app"), &cwd), cwd.join("app"));
    assert_eq!(absolute(Path::new("./app/../site"), &cwd), cwd.join("site"));
    assert_eq!(absolute(Path::new("."), &cwd), cwd);
    let elsewhere = std::env::temp_dir().join("x");
    assert_eq!(absolute(&elsewhere, &cwd), elsewhere);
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
