use std::cell::Cell;
use std::path::Path;

use super::*;
use crate::helper::helper_linux_path;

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
    // A refused value later on does not undo a good one before it, nor the other way round.
    assert_eq!(
        root_from_wsl_conf("[automount]\nroot = /win\nroot = ../x\n").as_deref(),
        Some("/win")
    );
}

#[test]
fn a_root_of_the_longest_length_is_taken() {
    let root = format!("/{}", "x".repeat(MAX_ROOT - 1));
    let text = format!("[automount]\nroot = {root}\n");
    assert_eq!(root_from_wsl_conf(&text).as_deref(), Some(root.as_str()));
}

#[test]
fn the_translator_of_a_distribution_with_another_root() {
    let roots = MountRoots::default();
    let t = roots
        .translator("Ubuntu", |_| {
            ConfRead::Text("[automount]\nroot = /win/\n".into())
        })
        .expect("a translator");
    assert_eq!(
        t.to_linux(r"C:\Users\Me\site").as_deref(),
        Ok("/win/c/Users/Me/site")
    );
    assert_eq!(t.to_linux(r"D:\").as_deref(), Ok("/win/d"));
    assert_eq!(
        helper_linux_path(&t, r"C:\Program Files\rBrowser", None).as_deref(),
        Ok("/win/c/Program Files/rBrowser/rbrowser-wsl")
    );
    let t = MountRoots::default()
        .translator("Ubuntu", |_| {
            ConfRead::Text("[automount]\nroot = /\n".into())
        })
        .expect("a translator");
    assert_eq!(
        t.to_linux(r"C:\Tools\rbrowser").as_deref(),
        Ok("/c/Tools/rbrowser")
    );
}

#[test]
fn without_wsl_conf_or_its_key_the_root_is_mnt() {
    for read in [
        ConfRead::Missing,
        ConfRead::Unavailable,
        ConfRead::Text("[boot]\nsystemd=true\n".into()),
        ConfRead::Text("[automount]\nroot = ../x\n".into()),
    ] {
        let t = MountRoots::default()
            .translator("Ubuntu", move |_| read)
            .expect("a translator");
        assert_eq!(t.to_linux(r"C:\x").as_deref(), Ok("/mnt/c/x"));
    }
}

#[test]
fn the_root_is_read_once_per_distribution() {
    let roots = MountRoots::default();
    let reads = Cell::new(0);
    let read = |distro: &str| {
        reads.set(reads.get() + 1);
        assert_eq!(distro, "Ubuntu");
        ConfRead::Text("[automount]\nroot = /win\n".into())
    };
    assert_eq!(roots.root("Ubuntu", read), "/win");
    assert_eq!(roots.root("Ubuntu", read), "/win");
    assert_eq!(roots.root("UBUNTU", read), "/win");
    assert_eq!(reads.get(), 1);
    assert_eq!(
        roots.root("Debian", |_| ConfRead::Missing),
        DEFAULT_MOUNT_ROOT
    );
    assert_eq!(
        roots.root("Debian", |_| ConfRead::Text(String::new())),
        DEFAULT_MOUNT_ROOT
    );
}

/// A distribution that could not be reached (stopped, the share not up yet) is asked again.
#[test]
fn an_unavailable_wsl_conf_is_read_again() {
    let roots = MountRoots::default();
    assert_eq!(
        roots.root("Ubuntu", |_| ConfRead::Unavailable),
        DEFAULT_MOUNT_ROOT
    );
    assert_eq!(
        roots.root("Ubuntu", |_| ConfRead::Text(
            "[automount]\nroot = /\n".into()
        )),
        "/"
    );
}

/// An invalid distribution name is refused before anything is read.
#[test]
fn an_invalid_distribution_is_refused_unread() {
    let read = |_: &str| -> ConfRead { panic!("nothing is read for an invalid name") };
    assert_eq!(
        MountRoots::default().translator("a\\b", read),
        Err(PathError::InvalidDistro("a\\b".into()))
    );
}

#[test]
fn a_capped_read_of_the_file() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let small = dir.path().join("wsl.conf");
    std::fs::write(&small, "[automount]\nroot = /win\n").expect("written");
    match read_capped(&small) {
        ConfRead::Text(text) => assert_eq!(root_from_wsl_conf(&text).as_deref(), Some("/win")),
        other => panic!("{other:?}"),
    }
    let big = dir.path().join("big.conf");
    let mut text = "[automount]\nroot = /win\n".to_owned();
    text.push_str(&"#".repeat(usize::try_from(MAX_WSL_CONF).expect("fits")));
    std::fs::write(&big, text).expect("written");
    assert_eq!(read_capped(&big), ConfRead::Missing);
    assert_eq!(read_capped(&dir.path().join("none")), ConfRead::Missing);
    // A folder where the file should be: not read, and not taken as the answer for good.
    assert_eq!(read_capped(dir.path()), ConfRead::Unavailable);
}

/// The file path and the share root of each host, in the order tried.
fn shares() -> [(&'static str, &'static str); 2] {
    [
        (
            r"\\wsl.localhost\Ubuntu\etc\wsl.conf",
            r"\\wsl.localhost\Ubuntu\",
        ),
        (r"\\wsl$\Ubuntu\etc\wsl.conf", r"\\wsl$\Ubuntu\"),
    ]
}

#[test]
fn the_file_is_read_through_the_first_share_that_has_it() {
    let [(first, _), (second, _)] = shares();
    let read = through_shares(
        "Ubuntu",
        |path| {
            if path == Path::new(first) {
                ConfRead::Text("[automount]\nroot = /\n".into())
            } else {
                panic!("only the first share is read: {path:?}")
            }
        },
        |_| panic!("a file that was read needs no share check"),
    );
    assert_eq!(read, ConfRead::Text("[automount]\nroot = /\n".into()));
    let read = through_shares(
        "Ubuntu",
        |path| {
            if path == Path::new(second) {
                ConfRead::Text("x".into())
            } else {
                ConfRead::Missing
            }
        },
        |_| false,
    );
    assert_eq!(read, ConfRead::Text("x".into()));
}

/// No file on a share that answers: there is none, for good.
#[test]
fn no_file_on_a_reachable_share_is_missing() {
    let [(_, root), _] = shares();
    let read = through_shares(
        "Ubuntu",
        |_| ConfRead::Missing,
        |share| share == Path::new(root),
    );
    assert_eq!(read, ConfRead::Missing);
}

/// Windows reports an unreachable share (WSL not up yet) as "not found" too: that is no answer,
/// so the file is read again next time.
#[test]
fn not_found_on_an_unreachable_share_is_unavailable() {
    let read = through_shares("Ubuntu", |_| ConfRead::Missing, |_| false);
    assert_eq!(read, ConfRead::Unavailable);
    let read = through_shares("Ubuntu", |_| ConfRead::Unavailable, |_| true);
    assert_eq!(read, ConfRead::Unavailable);
    let roots = MountRoots::default();
    let unreachable = |distro: &str| through_shares(distro, |_| ConfRead::Missing, |_| false);
    assert_eq!(roots.root("Ubuntu", unreachable), DEFAULT_MOUNT_ROOT);
    assert_eq!(
        roots.root("Ubuntu", |_| ConfRead::Text(
            "[automount]\nroot = /\n".into()
        )),
        "/"
    );
}

/// The root alone, for a Linux path written for the distribution (RB-100-65): a name that
/// cannot be a distribution is refused, nothing read.
#[test]
fn the_mount_root_of_an_invalid_distribution_is_refused() {
    assert_eq!(
        mount_root("a\\b"),
        Err(PathError::InvalidDistro("a\\b".into()))
    );
}

/// Off Windows there is no share to read: the default.
#[cfg(not(windows))]
#[test]
fn the_mount_root_off_windows_is_mnt() {
    assert_eq!(mount_root("Ubuntu").as_deref(), Ok(DEFAULT_MOUNT_ROOT));
}
