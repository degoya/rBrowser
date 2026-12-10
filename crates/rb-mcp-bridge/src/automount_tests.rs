use std::cell::RefCell;
use std::path::{Path, PathBuf};

use super::*;

/// The same cases as `rb_wsl::automount`'s (RB-100-64), so both crates read a `wsl.conf` alike.
#[test]
fn the_root_of_a_wsl_conf() {
    let cases: &[(&str, Option<&str>)] = &[
        ("[automount]\nroot = /\n", Some("/")),
        ("[automount]\nroot=/win/\n", Some("/win")),
        ("[automount]\r\nroot = /win/\r\n", Some("/win")),
        ("[automount]\nroot = \"/win/\"\n", Some("/win")),
        ("[automount]\nroot = '/win'\n", Some("/win")),
        (
            "[automount]\nroot = /win/ # where the drives go\n",
            Some("/win"),
        ),
        (
            "[automount]\nroot = \"/my drives\" # quoted\n",
            Some("/my drives"),
        ),
        ("  [ AutoMount ]  \n  ROOT   =   /win  \n", Some("/win")),
        ("\u{feff}[automount]\nroot = /win\n", Some("/win")),
        ("[automount]\nroot = //win//drives/\n", Some("/win/drives")),
        ("[automount]\nroot = /a\nroot = /b\n", Some("/b")),
        (
            "[automount]  # where the drives go\nroot = /win\n",
            Some("/win"),
        ),
        ("[automount];drives\nroot = /win\n", Some("/win")),
        (
            "[boot]\nsystemd=true\n\n[automount]\nenabled = true\noptions = \"metadata\"\nroot = /win\n[network]\nhostname = x\n",
            Some("/win"),
        ),
    ];
    for (text, root) in cases {
        assert_eq!(root_from_wsl_conf(text).as_deref(), *root, "{text:?}");
    }
}

#[test]
fn comments_sections_and_missing_keys_leave_the_default() {
    for text in [
        "",
        "[boot]\nsystemd=true\n",
        "[automount]\nenabled = true\n",
        "[automount]\n# root = /win\n",
        "[automount]\n; root = /win\n",
        "root = /win\n",
        "[network]\nroot = /win\n",
        "[network] # [automount]\nroot = /win\n",
        "[automount\nroot = /win\n",
        "[automount]\nroot\n",
        "[automount]\nrootdir = /win\n",
        "[automount]\nroot =\n",
        "[automount]\nroot = \"\"\n",
    ] {
        assert_eq!(root_from_wsl_conf(text), None, "{text:?}");
    }
}

#[test]
fn a_root_that_is_not_a_plain_absolute_path_is_refused() {
    let long = format!("[automount]\nroot = /{}\n", "x".repeat(MAX_ROOT));
    for text in [
        "[automount]\nroot = win\n",
        "[automount]\nroot = ./win\n",
        "[automount]\nroot = /mnt/../etc\n",
        "[automount]\nroot = C:\\win\n",
        "[automount]\nroot = /win\\drives\n",
        "[automount]\nroot = \"/win\u{7}\"\n",
        "[automount]\nroot = \"/win\n",
        long.as_str(),
    ] {
        assert_eq!(root_from_wsl_conf(text), None, "{text:?}");
    }
    // A refused value later on does not undo a good one before it.
    assert_eq!(
        root_from_wsl_conf("[automount]\nroot = /win\nroot = ../x\n").as_deref(),
        Some("/win")
    );
    let root = format!("/{}", "x".repeat(MAX_ROOT - 1));
    let text = format!("[automount]\nroot = {root}\n");
    assert_eq!(root_from_wsl_conf(&text).as_deref(), Some(root.as_str()));
}

#[test]
fn the_file_is_looked_for_on_both_shares_of_a_valid_distribution() {
    assert_eq!(
        conf_paths("Ubuntu"),
        [
            PathBuf::from(r"\\wsl.localhost\Ubuntu\etc\wsl.conf"),
            PathBuf::from(r"\\wsl$\Ubuntu\etc\wsl.conf"),
        ]
    );
    assert!(conf_paths("a\\b").is_empty());
    assert!(conf_paths("").is_empty());
}

#[test]
fn the_root_comes_from_the_first_share_that_has_the_file() {
    let asked = RefCell::new(Vec::new());
    let root = root_through_shares("Ubuntu", |path| {
        asked.borrow_mut().push(path.to_path_buf());
        path.to_string_lossy()
            .starts_with(r"\\wsl$")
            .then(|| "[automount]\nroot = /win/\n".to_owned())
    });
    assert_eq!(root, "/win");
    assert_eq!(*asked.borrow(), conf_paths("Ubuntu"));
    let root = root_through_shares("Ubuntu", |_| Some("[automount]\nroot = /\n".to_owned()));
    assert_eq!(root, "/");
}

/// No `wsl.conf`, an unreachable share, a file without the key or with a refused root: `/mnt`,
/// as before RB-100-65.
#[test]
fn without_wsl_conf_or_its_key_the_root_is_mnt() {
    assert_eq!(root_through_shares("Ubuntu", |_| None), DEFAULT_MOUNT_ROOT);
    for text in ["[boot]\nsystemd=true\n", "[automount]\nroot = ../x\n"] {
        assert_eq!(
            root_through_shares("Ubuntu", |_| Some(text.to_owned())),
            DEFAULT_MOUNT_ROOT
        );
    }
    let read = |_: &Path| -> Option<String> { panic!("nothing is read for an invalid name") };
    assert_eq!(root_through_shares("..", read), DEFAULT_MOUNT_ROOT);
}

#[test]
fn a_capped_read_of_the_file() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let small = dir.path().join("wsl.conf");
    std::fs::write(&small, "[automount]\nroot = /win\n").expect("written");
    assert_eq!(
        read_capped(&small)
            .as_deref()
            .and_then(root_from_wsl_conf)
            .as_deref(),
        Some("/win")
    );
    let big = dir.path().join("big.conf");
    let mut text = "[automount]\nroot = /win\n".to_owned();
    text.push_str(&"#".repeat(usize::try_from(MAX_WSL_CONF).expect("fits")));
    std::fs::write(&big, text).expect("written");
    assert_eq!(read_capped(&big), None);
    assert_eq!(read_capped(&dir.path().join("none")), None);
    assert_eq!(read_capped(dir.path()), None);
}
