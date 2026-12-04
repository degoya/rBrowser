use std::sync::Arc;

use rb_ipc::PathKind;
use serde_json::json;
use tokio::runtime::Handle;

use super::*;
use crate::cdp::fake::FakeBrowser;
use crate::cdp::lock;
use crate::control::CoreSetup;
use crate::host::Host;
use crate::host::state::default_config;
use crate::host::ui::recording::{RecordingUi, UiCall};

fn core(ui: &Arc<RecordingUi>) -> Arc<Core> {
    let (_fake, router) = FakeBrowser::connect();
    let host = Host::new(ui.clone(), router, Handle::current());
    host.open_config(default_config(), None).expect("opens");
    Core::new(host, ui.clone(), Handle::current(), CoreSetup::default())
}

fn picks(ui: &RecordingUi) -> Vec<PathKind> {
    ui.calls()
        .into_iter()
        .filter_map(|call| match call {
            UiCall::PickPath(pick) => Some(pick.kind),
            _ => None,
        })
        .collect()
}

fn pages(ui: &RecordingUi) -> Vec<String> {
    ui.calls()
        .into_iter()
        .filter_map(|call| match call {
            UiCall::SettingsWindow(url) => Some(url),
            _ => None,
        })
        .collect()
}

#[test]
fn the_commands_take_no_arguments() {
    assert!(no_args(&Value::Null).is_ok());
    assert!(no_args(&json!({})).is_ok());
    for args in [json!({ "path": "/tmp" }), json!("x"), json!([1]), json!(1)] {
        assert!(
            matches!(no_args(&args), Err(CommandError::InvalidArgs(_))),
            "{args}"
        );
    }
}

/// RB-100-21: a folder with a config is a project to start; any other folder becomes a new
/// project in the setup wizard.
#[test]
fn a_folder_with_a_config_opens_any_other_becomes_a_new_project() {
    let dir = tempfile::tempdir().expect("temp dir");
    assert_eq!(next(dir.path()), Next::NewProject(dir.path().to_path_buf()));
    let config = dir.path().join(rb_config::CONFIG_DIR);
    std::fs::create_dir_all(&config).expect("config dir");
    assert_eq!(next(dir.path()), Next::NewProject(dir.path().to_path_buf()));
    std::fs::write(config.join(rb_config::CONFIG_FILE), "{}").expect("config");
    assert_eq!(next(dir.path()), Next::Start(dir.path().to_path_buf()));
}

#[tokio::test]
async fn open_asks_for_a_folder_and_a_cancel_opens_nothing() {
    let ui = Arc::new(RecordingUi::default());
    let core = core(&ui);
    open(&core, &Value::Null).expect("asks");
    assert_eq!(picks(&ui), vec![PathKind::Folder]);
    assert!(pages(&ui).is_empty(), "{:?}", ui.calls());
}

#[tokio::test]
async fn a_folder_without_a_project_opens_the_wizards_project_step() {
    let dir = tempfile::tempdir().expect("temp dir");
    let ui = Arc::new(RecordingUi::default());
    let core = core(&ui);
    *lock(&ui.picked) = Some(dir.path().to_path_buf());
    open(&core, &json!({})).expect("asks");
    let pages = pages(&ui);
    assert_eq!(pages.len(), 1, "{pages:?}");
    assert!(pages[0].contains("setup/project"), "{pages:?}");
}

#[tokio::test]
async fn new_opens_the_wizards_project_step_without_a_dialog() {
    let ui = Arc::new(RecordingUi::default());
    let core = core(&ui);
    new_project(&core, &Value::Null).expect("opens");
    assert!(picks(&ui).is_empty());
    let pages = pages(&ui);
    assert_eq!(pages.len(), 1, "{pages:?}");
    assert!(pages[0].contains("setup/project"), "{pages:?}");
    assert!(matches!(
        new_project(&core, &json!({ "folder": "/" })),
        Err(CommandError::InvalidArgs(_))
    ));
}

/// A failure after the dialog names its own key; one that is no key says the folder was not
/// opened - never that a start failed when nothing was started.
#[test]
fn a_failure_after_the_dialog_says_what_failed() {
    let key = |message: CoreToShell| match message {
        CoreToShell::Notification(notice) => notice.message_key,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        key(failed(&CommandError::Failed(
            super::super::recent::NOT_STARTED_KEY.to_owned()
        ))),
        super::super::recent::NOT_STARTED_KEY
    );
    assert_eq!(
        key(failed(&CommandError::InvalidArgs("x".to_owned()))),
        NOT_OPENED_KEY
    );
}

/// A folder whose name is no text never reaches the wizard under another, lossy name.
#[cfg(unix)]
#[tokio::test]
async fn a_folder_name_that_is_no_text_is_refused_not_renamed() {
    use std::os::unix::ffi::OsStrExt as _;
    let ui = Arc::new(RecordingUi::default());
    let core = core(&ui);
    let folder = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/a\xffb"));
    assert!(matches!(
        wizard(&core, Some(folder)),
        Err(CommandError::InvalidArgs(_))
    ));
    assert!(pages(&ui).is_empty());
}
