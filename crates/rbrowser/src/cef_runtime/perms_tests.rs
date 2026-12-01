use std::path::{Path, PathBuf};

use super::*;

const ME: u32 = 1000;

#[test]
fn only_the_person_or_root_and_nobody_else_writing() {
    assert!(!loose(
        Owner {
            uid: ME,
            mode: 0o40755
        },
        ME
    ));
    assert!(!loose(
        Owner {
            uid: 0,
            mode: 0o40755
        },
        ME
    ));
    assert!(
        loose(
            Owner {
                uid: 1001,
                mode: 0o40755
            },
            ME
        ),
        "another user's"
    );
    assert!(
        loose(
            Owner {
                uid: ME,
                mode: 0o40775
            },
            ME
        ),
        "group-writable"
    );
    assert!(
        loose(
            Owner {
                uid: 0,
                mode: 0o41777
            },
            ME
        ),
        "world-writable, /tmp"
    );
}

#[test]
fn the_folders_go_up_to_the_home_folder_or_the_root() {
    assert_eq!(
        chain(Path::new("/home/a/cef/build"), Some(Path::new("/home/a"))),
        [
            PathBuf::from("/home/a/cef/build"),
            PathBuf::from("/home/a/cef"),
            PathBuf::from("/home/a"),
        ]
    );
    assert_eq!(
        chain(Path::new("/opt/cef"), Some(Path::new("/home/a"))),
        [
            PathBuf::from("/opt/cef"),
            PathBuf::from("/opt"),
            PathBuf::from("/")
        ]
    );
}

#[test]
fn a_loose_folder_above_the_build_is_named() {
    let folders = chain(Path::new("/home/a/shared/cef"), Some(Path::new("/home/a")));
    let owner_of = |path: &Path| {
        Some(if path == Path::new("/home/a/shared") {
            Owner {
                uid: ME,
                mode: 0o40777,
            }
        } else {
            Owner {
                uid: ME,
                mode: 0o40755,
            }
        })
    };
    assert_eq!(
        first_loose(&folders, ME, owner_of),
        Some(PathBuf::from("/home/a/shared"))
    );
    assert_eq!(
        first_loose(&folders, ME, |_| Some(Owner {
            uid: ME,
            mode: 0o40700
        })),
        None
    );
    assert_eq!(
        first_loose(&folders, ME, |_| None),
        Some(PathBuf::from("/home/a/shared/cef")),
        "an owner that cannot be read is no proof"
    );
}
