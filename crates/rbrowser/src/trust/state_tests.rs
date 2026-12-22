use std::sync::mpsc;
use std::time::Duration;

use rb_ipc::{ShellToCore, TrustDecision};
use serde_json::Value;

use crate::trust::tests::{setup, setup_with};
use crate::trust::{ipc, on_start, run_command};

#[tokio::test]
async fn the_plugins_follow_a_decision_and_a_revocation_at_once() {
    let s = setup();
    on_start(&s.core);
    let services = crate::plugins::services::shared();
    services.bind(&s.core);
    assert!(services.local_now().is_empty(), "no own origin untrusted");
    s.decide(TrustDecision::Trust).expect("trusts");
    assert_eq!(
        services.local_now().len(),
        1,
        "the one origin of startUrl and the environment"
    );
    run_command(&s.core, "trust.revoke", &Value::Null)
        .expect("claimed")
        .expect("revokes");
    assert!(services.local_now().is_empty(), "closed again at once");
}

/// A project with nothing protected: only a start URL on a local port.
fn plain_project(root: &std::path::Path) {
    std::fs::create_dir_all(root.join(".rbrowser")).expect("dir");
    std::fs::write(
        root.join(".rbrowser/config.json"),
        r#"{ "version": 1, "startUrl": "http://127.0.0.1:18765/" }"#,
    )
    .expect("config");
}

#[tokio::test]
async fn a_project_with_nothing_protected_is_trusted_only_on_the_persons_request() {
    let s = setup_with(plain_project);
    on_start(&s.core);
    assert!(
        s.prompts().is_empty(),
        "no banner for a project without protected parts"
    );
    assert!(!s.trusted());

    // The dialog asks, so a person can open the project's own origins to the plugins.
    ipc(&s.core, &ShellToCore::GetTrust)
        .expect("claimed")
        .expect("answers");
    assert_eq!(s.prompts().len(), 1);
    assert_eq!(s.prompts()[0]["blocked"], serde_json::json!([]));
    s.decide(TrustDecision::Trust).expect("trusts");
    assert!(s.trusted());

    run_command(&s.core, "trust.revoke", &Value::Null)
        .expect("claimed")
        .expect("revokes");
    assert!(!s.trusted());
    run_command(&s.core, "trust.grant", &Value::Null)
        .expect("claimed")
        .expect("opens the dialog");
    assert!(!s.trusted(), "the command only asks");
    assert_eq!(
        s.prompts().len(),
        2,
        "asked again under the same id or a new one"
    );
}

/// The banner in the main window and the dialog in the pages window are two shells: a decision
/// taken in the dialog reaches the banner only as a `trust` event to every shell, which clears
/// its prompt (the badge "Restricted: n blocked" stayed after the grant, owner 2026-12-11).
#[tokio::test]
async fn a_decision_tells_every_shell_the_project_is_trusted() {
    let s = setup();
    on_start(&s.core);
    s.decide(TrustDecision::Trust).expect("trusts");
    let told = s
        .sent()
        .into_iter()
        .filter(|message| message["type"] == "trust")
        .collect::<Vec<_>>();
    assert_eq!(told.len(), 1, "one trust event: {told:?}");
    assert_eq!(told[0]["current"]["trusted"], true, "{told:?}");
}

/// Restricted changes nothing, so no shell is told anything.
#[tokio::test]
async fn restricted_tells_no_shell() {
    let s = setup();
    on_start(&s.core);
    s.decide(TrustDecision::Restricted)
        .expect("stays restricted");
    assert!(
        !s.sent().iter().any(|message| message["type"] == "trust"),
        "{:?}",
        s.sent()
    );
}

/// RB-100-71: the shell's trust messages come in on the CEF UI thread and need the one check's
/// lock, which an own write or a check on another thread holds: the calling thread goes on, the
/// answer follows once the lock is free.
#[tokio::test(flavor = "multi_thread")]
async fn a_revocation_never_holds_the_calling_thread_for_a_check() {
    let s = setup();
    on_start(&s.core);
    let (held_tx, held_rx) = mpsc::channel::<()>();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let holder = std::thread::spawn(move || {
        let _check = super::one_check();
        held_tx.send(()).expect("told");
        // The give-up deadline: a caller that waits for the lock never releases it.
        release_rx.recv_timeout(Duration::from_secs(5)).is_ok()
    });
    held_rx.recv().expect("held");
    let request = serde_json::to_string(&ShellToCore::RevokeTrust {
        root: s.root().to_string_lossy().into_owned(),
    })
    .expect("json");
    let (answer_tx, answer_rx) = mpsc::channel();
    crate::ipc::dispatch_to(&s.core, &request, move |answer| {
        let _ = answer_tx.send(answer);
    });
    let _ = release_tx.send(());
    assert!(
        holder.join().expect("joined"),
        "the calling thread waited for the check"
    );
    answer_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("answered")
        .expect("revoked");
}
