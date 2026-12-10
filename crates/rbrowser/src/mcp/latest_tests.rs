use std::fs;
use std::sync::Mutex;

use rb_engine::ViewId;

use super::{PNG_SIGNATURE, screenshot_png, screenshots};
use crate::capture::{ScreenshotAnswer, ShotAnswer, latest};

fn shot(view: u32, path: &str) -> ShotAnswer {
    ShotAnswer {
        view: Some(ViewId(view)),
        label: format!("view {view}"),
        width: 2,
        height: 2,
        path: Some(path.to_owned()),
        png_base64: None,
        error: None,
        truncated: false,
        page_height: None,
        images_pending: false,
    }
}

/// The record is one per process: the tests that set it take turns.
static RECORD: Mutex<()> = Mutex::new(());

#[test]
fn the_files_of_the_last_screenshots_are_read_by_index_within_the_limit() {
    let _turn = rb_util::lock(&RECORD);
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path();
    assert!(screenshots(Some(root)).is_none());
    assert_eq!(
        screenshot_png(Some(root), 0, 1024)
            .expect_err("none yet")
            .code,
        "screenshots.none"
    );
    let first = root.join("mobile.png");
    let overview = root.join("overview.png");
    let png = [PNG_SIGNATURE.as_slice(), b"IHDR".as_slice()].concat();
    fs::write(&first, &png).expect("written");
    fs::write(&overview, vec![7; 2000]).expect("written");
    latest::remember(
        root,
        &ScreenshotAnswer {
            shots: vec![shot(1, &first.to_string_lossy())],
            overview: Some(ShotAnswer {
                view: None,
                ..shot(0, &overview.to_string_lossy())
            }),
            folder: Some(root.to_string_lossy().into_owned()),
        },
    );
    let listed = screenshots(Some(root)).expect("listed");
    assert_eq!(listed["shots"][0]["path"], first.to_string_lossy().as_ref());
    assert_eq!(screenshot_png(Some(root), 0, 1024).expect("the first"), png);
    // The overview is the last file; over the limit it is refused, not cut.
    let refused = screenshot_png(Some(root), 1, 1024).expect_err("too large");
    assert_eq!(refused.code, "answer.too_large");
    assert_eq!(refused.settings_key.as_deref(), Some("mcp.maxAnswerBytes"));
    assert_eq!(
        screenshot_png(Some(root), 2, 1024)
            .expect_err("past the end")
            .code,
        "screenshots.none"
    );
    // Only a PNG is answered: a file put in its place that is none is refused.
    fs::write(&first, b"not an image").expect("written");
    let no_png = screenshot_png(Some(root), 0, 1024).expect_err("no PNG");
    assert_eq!(no_png.code, "screenshots.none");
    assert!(
        no_png.message.contains("no PNG"),
        "refused for its signature: {}",
        no_png.message
    );
    fs::remove_file(first).expect("removed");
    assert_eq!(
        screenshot_png(Some(root), 0, 1024).expect_err("gone").code,
        "screenshots.none"
    );
    assert!(screenshots(None).is_none(), "no project, nothing");
}

/// A link put in the place of a screenshot file is refused before anything is opened: not
/// followed to a PNG, to one larger than the limit (no `answer.too_large`, so its size was never
/// asked) or to one nobody may read (no "gone", so no open was tried) - 0 bytes of its target are
/// read (RB-090-06).
#[cfg(unix)]
#[test]
fn a_linked_screenshot_file_is_refused_and_its_target_never_read() {
    use std::os::unix::fs::PermissionsExt as _;

    let _turn = rb_util::lock(&RECORD);
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path();
    let shot_file = root.join("mobile.png");
    let small = root.join("elsewhere.png");
    let large = root.join("large.png");
    let unreadable = root.join("unreadable.png");
    let png = [PNG_SIGNATURE.as_slice(), b"IHDR".as_slice()].concat();
    fs::write(&small, &png).expect("written");
    fs::write(&large, [png.as_slice(), &[0_u8; 4096][..]].concat()).expect("written");
    fs::write(&unreadable, &png).expect("written");
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).expect("no access");
    latest::remember(
        root,
        &ScreenshotAnswer {
            shots: vec![shot(1, &shot_file.to_string_lossy())],
            overview: None,
            folder: Some(root.to_string_lossy().into_owned()),
        },
    );
    for target in [&small, &large, &unreadable] {
        let _ = fs::remove_file(&shot_file);
        std::os::unix::fs::symlink(target, &shot_file).expect("a link");
        let refused = screenshot_png(Some(root), 0, 1024).expect_err("a link");
        assert_eq!(refused.code, "screenshots.none", "{}", target.display());
        assert!(
            refused.message.contains("no longer a plain file"),
            "{}: {}",
            target.display(),
            refused.message
        );
    }
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o600)).expect("access again");
    assert_eq!(
        fs::read(&small).expect("the target"),
        png,
        "the target is unchanged"
    );
}
