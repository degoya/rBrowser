//! When a crashed child is started again (RB-100-57): one rule for the sidecar, the WSL helper
//! and the external views. The wait before a restart starts at a first delay and doubles with
//! every further crash in a row, up to a longest wait; one crash more than the policy allows
//! ends the automatic restarts.
//!
//! The policy says how long and how often; the caller keeps the count. Which crashes still count
//! is the caller's too, within [`RestartPolicy::window`]: the sidecar and an external view start
//! a new count after a run that lasted that long, the WSL helper forgets crashes older than it.

use std::time::Duration;

/// The restart rules of one kind of child.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestartPolicy {
    /// The most crashes in a row that are restarted; one more gives up.
    pub max_crashes: u32,
    /// The time over which crashes count together: a run this long starts the count again
    /// (sidecar, external view), a crash this old no longer counts (WSL helper).
    pub window: Duration,
    /// The wait before the first restart; it doubles with every further crash.
    pub first_delay: Duration,
    /// The longest wait.
    pub max_delay: Duration,
}

impl RestartPolicy {
    /// The Node sidecar (`rb-sidecar`): five restarts from 500 ms, at most 30 s.
    pub const SIDECAR: Self = Self {
        max_crashes: 5,
        window: Duration::from_secs(60),
        first_delay: Duration::from_millis(500),
        max_delay: Duration::from_secs(30),
    };

    /// The WSL helper (`rb-wsl`): five restarts within a minute from 500 ms, at most 8 s - a
    /// watcher the reload waits on, so it never waits long.
    pub const WSL_HELPER: Self = Self {
        max_crashes: 5,
        window: Duration::from_secs(60),
        first_delay: Duration::from_millis(500),
        max_delay: Duration::from_secs(8),
    };

    /// An external view's engine (`rb-engine`, Firefox and WebKit windows): three restarts from
    /// 1 s. It had no cap; its waits (1, 2, 4 s) never reach the 30 s of the sidecar, which now
    /// bounds a policy given more attempts as well.
    pub const EXTERNAL_VIEW: Self = Self {
        max_crashes: 3,
        window: Duration::from_secs(60),
        first_delay: Duration::from_secs(1),
        max_delay: Duration::from_secs(30),
    };

    /// The wait before the restart after crash number `crash` in a row (1-based), or `None`
    /// when the policy gives up (and for crash 0, which is no crash).
    #[must_use]
    pub fn delay(&self, crash: u32) -> Option<Duration> {
        if crash == 0 || crash > self.max_crashes {
            return None;
        }
        let factor = 1u32.checked_shl(crash - 1).unwrap_or(u32::MAX);
        Some(self.first_delay.saturating_mul(factor).min(self.max_delay))
    }
}

#[cfg(test)]
#[path = "restart_tests.rs"]
mod tests;
