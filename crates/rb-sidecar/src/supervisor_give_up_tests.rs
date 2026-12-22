//! Callers that give up (a plugin call's timeout) while the sidecar starts or a crash is cleared
//! away (RB-100-71).

use std::time::Duration;

use serde_json::{Value, json};

use super::tests::{FakeLauncher, Mode, sidecar};

/// The start goes on without the caller that began it; the next one waits for it and begins
/// none of its own.
#[tokio::test(start_paused = true)]
async fn a_slow_start_goes_on_when_its_caller_gives_up() {
    // The ping is answered after 5 s.
    let launcher = FakeLauncher::with(&[Mode::SlowPing]);
    let sidecar = sidecar(&launcher);
    for _ in 0..2 {
        let first =
            tokio::time::timeout(Duration::from_secs(1), sidecar.request("a", Value::Null)).await;
        assert!(first.is_err(), "the caller gave up first");
    }
    assert_eq!(
        sidecar.request("a", Value::Null).await.expect("answer"),
        json!("a")
    );
    assert_eq!(launcher.launches(), 1, "one start for all callers");
}

/// A restart by hand goes on as well.
#[tokio::test(start_paused = true)]
async fn a_slow_restart_goes_on_when_its_caller_gives_up() {
    let launcher = FakeLauncher::with(&[Mode::SlowPing]);
    let sidecar = sidecar(&launcher);
    let restart = tokio::time::timeout(Duration::from_secs(1), sidecar.restart()).await;
    assert!(restart.is_err(), "the caller gave up first");
    assert_eq!(
        sidecar.request("a", Value::Null).await.expect("answer"),
        json!("a")
    );
    assert_eq!(launcher.launches(), 1);
}

/// The crash counts although the caller that found it gives up while the process is still being
/// killed: with no crash allowed, the next request is refused instead of starting a new one.
#[cfg(unix)]
#[tokio::test]
async fn a_crash_counts_when_the_caller_gives_up_while_the_process_ends() {
    use std::sync::Arc;
    use std::task::Poll;

    use super::tests::policy;
    use super::{Launched, Launcher, RestartPolicy, Sidecar};
    use crate::error::SidecarError;

    /// The fake with a real process beside its pipes, whose end has to be waited for.
    struct WithProcess(Arc<FakeLauncher>);

    impl Launcher for WithProcess {
        async fn launch(&self) -> Result<Launched, SidecarError> {
            use rb_process::NoConsoleWindow;
            let mut launched = self.0.launch().await?;
            let child = tokio::process::Command::new("sleep")
                .arg("60")
                .no_console_window()
                .kill_on_drop(true)
                .spawn()
                .map_err(SidecarError::Spawn)?;
            launched.child = Some(child);
            Ok(launched)
        }
    }

    let launcher = FakeLauncher::with(&[]);
    let no_crash = RestartPolicy {
        max_crashes: 0,
        ..policy()
    };
    let sidecar = Sidecar::with_policy(
        WithProcess(Arc::clone(&launcher)),
        Duration::from_secs(5),
        no_crash,
    );
    let error = sidecar
        .request("crash", Value::Null)
        .await
        .expect_err("crashed");
    assert!(matches!(error, SidecarError::Exited), "{error}");

    // Asked once, then given up.
    let mut request = Box::pin(sidecar.request("a", Value::Null));
    let pending =
        std::future::poll_fn(|cx| Poll::Ready(request.as_mut().poll(cx).is_pending())).await;
    assert!(pending, "the process was still ending");
    drop(request);

    let error = sidecar
        .request("a", Value::Null)
        .await
        .expect_err("gave up");
    assert!(
        matches!(error, SidecarError::CrashLoop { crashes: 1 }),
        "{error}"
    );
    assert_eq!(launcher.launches(), 1);
}
