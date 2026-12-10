use std::time::Duration;

use super::*;

fn delays(policy: &RestartPolicy) -> Vec<Option<Duration>> {
    (1..=policy.max_crashes + 1)
        .map(|crash| policy.delay(crash))
        .collect()
}

fn ms(value: u64) -> Option<Duration> {
    Some(Duration::from_millis(value))
}

#[test]
fn the_sidecar_restarts_five_times_and_waits_at_most_30_s() {
    let policy = RestartPolicy::SIDECAR;
    assert_eq!(
        policy,
        RestartPolicy {
            max_crashes: 5,
            window: Duration::from_secs(60),
            first_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(30),
        }
    );
    assert_eq!(
        delays(&policy),
        [ms(500), ms(1000), ms(2000), ms(4000), ms(8000), None]
    );
}

#[test]
fn the_wsl_helper_restarts_five_times_and_waits_at_most_8_s() {
    let policy = RestartPolicy::WSL_HELPER;
    assert_eq!(
        policy,
        RestartPolicy {
            max_crashes: 5,
            window: Duration::from_secs(60),
            first_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(8),
        }
    );
    assert_eq!(
        delays(&policy),
        [ms(500), ms(1000), ms(2000), ms(4000), ms(8000), None]
    );
}

/// The external views had no cap; their three waits (1, 2, 4 s) never reach the 30 s now set.
#[test]
fn an_external_view_restarts_three_times_and_waits_at_most_30_s() {
    let policy = RestartPolicy::EXTERNAL_VIEW;
    assert_eq!(
        policy,
        RestartPolicy {
            max_crashes: 3,
            window: Duration::from_secs(60),
            first_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(30),
        }
    );
    assert_eq!(delays(&policy), [ms(1000), ms(2000), ms(4000), None]);
}

#[test]
fn no_crash_is_no_restart() {
    assert_eq!(RestartPolicy::SIDECAR.delay(0), None);
}

#[test]
fn the_wait_doubles_up_to_the_cap() {
    let policy = RestartPolicy {
        max_crashes: 4,
        window: Duration::from_secs(60),
        first_delay: Duration::from_millis(100),
        max_delay: Duration::from_millis(250),
    };
    assert_eq!(delays(&policy), [ms(100), ms(200), ms(250), ms(250), None]);
}

#[test]
fn a_long_streak_saturates_instead_of_overflowing() {
    let policy = RestartPolicy {
        max_crashes: u32::MAX,
        window: Duration::from_secs(60),
        first_delay: Duration::from_secs(1),
        max_delay: Duration::MAX,
    };
    assert_eq!(
        policy.delay(40),
        Some(Duration::from_secs(u64::from(u32::MAX)))
    );
    assert_eq!(
        policy.delay(u32::MAX),
        Some(Duration::from_secs(u64::from(u32::MAX)))
    );
    let capped = RestartPolicy {
        max_delay: Duration::from_secs(30),
        ..policy
    };
    assert_eq!(capped.delay(u32::MAX), Some(Duration::from_secs(30)));
}
