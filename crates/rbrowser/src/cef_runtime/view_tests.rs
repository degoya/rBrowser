use std::io;
use std::path::Path;

use rb_ipc::{CefRuntimeKind, ShellToCore};

use super::*;
use crate::cef_runtime::confirm;
use crate::cef_runtime::layout::Platform;
use crate::cef_runtime::status::Running;
use crate::cef_runtime::test_support::{PINNED, distribution};

const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn no_guard(_root: &Path) -> Result<(), crate::cef_runtime::check::Problem> {
    Ok(())
}

fn hash(_file: &Path) -> io::Result<String> {
    Ok(SHA.to_owned())
}

fn looked(setting: &str, base: &Path) -> rb_ipc::CefRuntimeState {
    state_for(&Look {
        setting,
        running: &Running::Bundled,
        base: Some(base),
        platform: Some(Platform::Windows),
        expected: PINNED,
        hash: &hash,
        guard: &no_guard,
    })
}

#[test]
fn an_empty_setting_shows_the_bundled_runtime_only() {
    let dir = tempfile::tempdir().expect("temp dir");
    let state = looked("  ", dir.path());
    assert!(state.supported);
    assert_eq!(state.running, CefRuntimeKind::Bundled);
    assert_eq!(state.expected, PINNED);
    assert_eq!(state.path, None);
    assert_eq!(state.sha256, None);
    assert!(!state.confirmed);
}

#[test]
fn a_valid_folder_shows_its_hash_to_confirm() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("cef");
    distribution(&source, PINNED);
    let setting = source.to_string_lossy().into_owned();
    let state = looked(&setting, &dir.path().join("cef-runtime"));
    assert_eq!(state.path.as_deref(), Some(setting.as_str()));
    assert_eq!(state.problem, None);
    assert_eq!(state.sha256.as_deref(), Some(SHA));
    assert!(!state.confirmed);
}

#[test]
fn another_version_shows_both_versions_and_no_hash() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("cef");
    distribution(&source, "157.0.1+gabc+chromium-157.0.7000.1");
    let state = looked(&source.to_string_lossy(), dir.path());
    let problem = state.problem.expect("a problem");
    assert_eq!(problem.key, "cefruntime.problem.version");
    assert_eq!(problem.args["expected"], PINNED);
    assert_eq!(problem.args["found"], "157.0.1+gabc+chromium-157.0.7000.1");
    assert_eq!(state.sha256, None);
}

#[test]
fn a_confirmation_needs_the_settings_folder_and_the_hash_shown() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("cef");
    distribution(&source, PINNED);
    let base = dir.path().join("cef-runtime");
    let setting = source.to_string_lossy().into_owned();
    let confirm_with = |path: &str, sha256: &str| {
        confirm_for(
            &Look {
                setting: &setting,
                running: &Running::Bundled,
                base: Some(&base),
                platform: Some(Platform::Windows),
                expected: PINNED,
                hash: &hash,
                guard: &no_guard,
            },
            path,
            sha256,
        )
    };
    assert_eq!(
        confirm_with(&setting, &SHA.replace("0123", "9999")),
        Err(Refusal::Changed)
    );
    assert_eq!(
        confirm_with("C:/elsewhere", SHA),
        Err(Refusal::NotTheSetting)
    );
    assert_eq!(confirm::load(&base), None, "nothing kept");
    let state = confirm_with(&setting, SHA).expect("confirmed");
    assert!(state.confirmed);
    let kept = confirm::load(&base).expect("kept");
    assert_eq!(kept.sha256, SHA);
    assert!(kept.names(&setting));
    assert_eq!(kept.manifest.len(), 64, "bound to the runtime's manifest");
}

#[test]
fn a_folder_that_fails_the_check_is_never_confirmed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("cef");
    distribution(&source, "157.0.1");
    let setting = source.to_string_lossy().into_owned();
    let look = Look {
        setting: &setting,
        running: &Running::Bundled,
        base: Some(dir.path()),
        platform: Some(Platform::Windows),
        expected: PINNED,
        hash: &hash,
        guard: &no_guard,
    };
    assert_eq!(confirm_for(&look, &setting, SHA), Err(Refusal::Invalid));
    let unsupported = Look {
        platform: None,
        ..look
    };
    assert_eq!(
        confirm_for(&unsupported, &setting, SHA),
        Err(Refusal::Unsupported)
    );
    assert!(!state_for(&unsupported).supported);
}

#[test]
fn only_the_runtime_requests_are_this_modules() {
    assert!(is_request(&ShellToCore::GetCefRuntime));
    assert!(is_request(&ShellToCore::ConfirmCefRuntime {
        path: "C:/cef".to_owned(),
        sha256: SHA.to_owned(),
    }));
    assert!(!is_request(&ShellToCore::GetState));
    assert!(is_request_text(
        r#"{"type":"confirmCefRuntime","path":"C:/cef","sha256":"ab"}"#
    ));
    assert!(!is_request_text(r#"{"type":"getState"}"#));
}

#[test]
fn only_the_pages_window_sends_the_runtime_requests() {
    use crate::settings_window::guard::{KnownBrowsers, QueryOrigin, request_allowed};
    let known = KnownBrowsers {
        shell: 1,
        pages: 7,
        palette: 11,
        panels: 13,
        panels_dock: 21,
        history: 15,
        status_bar: 17,
        board: 19,
        gallery: 23,
    };
    let sends_from = |browser: i32, request: &str| {
        request_allowed(
            QueryOrigin {
                browser,
                main_frame: true,
                url: "rbrowser://ui/settings.html#/settings/engines",
            },
            known,
            request,
        )
    };
    for request in [
        r#"{"type":"getCefRuntime"}"#,
        r#"{"type":"confirmCefRuntime","path":"C:/cef","sha256":"ab"}"#,
    ] {
        assert!(
            sends_from(known.pages, request),
            "{request} from the pages window"
        );
        for other in [
            known.shell,
            known.palette,
            known.panels,
            known.panels_dock,
            known.status_bar,
            known.history,
            known.board,
            known.gallery,
        ] {
            assert!(
                !sends_from(other, request),
                "{request} from browser {other}"
            );
        }
    }
}
