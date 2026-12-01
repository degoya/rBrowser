use std::path::PathBuf;

use rb_ipc::{CoreToShell, NotificationLevel};

use super::*;

const PATH: &str = r"C:\cef\build";

fn refused(reason: Reason) -> Running {
    Running::Refused(Fallback {
        path: PATH.to_owned(),
        reason,
    })
}

#[test]
fn another_version_names_both_versions_at_the_start() {
    let running = refused(Reason::Check(Problem::Version {
        found: "157.0.1+gabc+chromium-157.0.7000.1".to_owned(),
    }));
    let Some(CoreToShell::Notification(notice)) =
        notification_of(&running, "158.0.6+g1+chromium-158.0.8127.89")
    else {
        panic!("a notice");
    };
    assert_eq!(notice.level, NotificationLevel::Warning);
    assert_eq!(notice.message_key, "cefruntime.notice.version");
    assert_eq!(notice.args["expected"], "158.0.6+g1+chromium-158.0.8127.89");
    assert_eq!(notice.args["found"], "157.0.1+gabc+chromium-157.0.7000.1");
    assert_eq!(notice.args["path"], PATH);
    assert_eq!(notice.settings_key.as_deref(), Some(SETTING_KEY));
}

#[test]
fn every_reason_has_a_notice_and_a_problem_text() {
    for reason in [
        Reason::Check(Problem::NotAFolder),
        Reason::Check(Problem::NoVersion),
        Reason::Check(Problem::Missing {
            file: "chrome_elf.dll".to_owned(),
        }),
        Reason::Check(Problem::Architecture {
            found: "x86_64".to_owned(),
            running: "arm64".to_owned(),
        }),
        Reason::Unreadable("denied".to_owned()),
        Reason::Unconfirmed,
        Reason::Copy("disk full".to_owned()),
        Reason::Start("not found".to_owned()),
        Reason::Check(Problem::Writable {
            path: "/home/a/shared".to_owned(),
        }),
        Reason::Unavailable,
        Reason::InUse,
        Reason::Loop,
        Reason::Stray,
    ] {
        let (notice, problem) = keys(&reason);
        assert!(notice.starts_with("cefruntime.notice."), "{notice}");
        assert!(problem.starts_with("cefruntime.problem."), "{problem}");
        let made = problem_of(&reason, PATH, "158.0.6");
        assert_eq!(made.key, problem);
        assert_eq!(made.args["expected"], "158.0.6");
        assert_eq!(made.args["path"], PATH);
    }
}

#[test]
fn the_bundled_runtime_and_the_own_one_say_nothing_at_the_start() {
    assert_eq!(notification_of(&Running::Bundled, "158.0.6"), None);
    let own = Running::Own {
        source: PATH.to_owned(),
        copy: PathBuf::from(r"C:\local\cef-runtime\158.0.6-01234567-89abcdef"),
    };
    assert_eq!(notification_of(&own, "158.0.6"), None);
}

#[test]
fn the_diagnostics_and_about_name_the_runtime_that_runs() {
    assert_eq!(describe(&Running::Bundled), "bundled");
    let own = Running::Own {
        source: PATH.to_owned(),
        copy: PathBuf::from(r"C:\local\copy"),
    };
    assert_eq!(
        describe(&own),
        format!("own: {PATH} (copy {})", r"C:\local\copy")
    );
    assert_eq!(own_source(&own), Some(PATH.to_owned()));
    assert_eq!(own_source(&Running::Bundled), None);
    assert_eq!(
        describe(&refused(Reason::Unconfirmed)),
        format!("bundled (own runtime {PATH} not started: not confirmed)")
    );
}
