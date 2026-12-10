//! The rate of a page script's messages to its panels (RB-100-59): a token bucket per plugin and
//! view in the core, before a message goes to the shell ([`super::PluginRuntime`]'s
//! `Inbox::emit`).
//!
//! The page a script runs in is not to be trusted, and a script that passes page data on (the
//! relay of framework-devtools, RB-100-35) lets the page send as often as it likes: without a
//! bound it floods the core, the IPC channel to the shell and the panel. The size of one message
//! is bounded elsewhere (64 KiB, `rb_plugin_host::parse_page_payload`); this bounds how many.
//!
//! **Fixed limits, every plugin alike** - third-party ones included, no setting. Sized from the
//! bundled page scripts (measured 2026-12-09): framework-devtools' relay sends the most, one
//! message of its `MAX_RELAY_CHARS` (4 Mi characters) as 263 chunks at once, and its backends'
//! timeline events with every pointer move; container-queries reports each resized container a
//! frame while a person drags; overlays reports a count only when it changes; hello-panel once a
//! load; the other page scripts send nothing to their panels. [`BURST`] holds two of the largest
//! relay messages twice over, [`PER_SECOND`] several messages a frame at 120 Hz.
//!
//! A message over the bucket is dropped: counted per plugin ([`EmitRate::dropped`]) and in the
//! app's timing counters (`rb_util::perf::names::PLUGIN_EMIT_DROPPED`, its count the messages
//! dropped), and logged at most once a [`LOG_EVERY`] per plugin with the number since the last
//! line.
//!
//! **Not here: a panel that is not open.** The core does not know which panels are attached -
//! the panels window keeps its frames (`ui/src/panels/bridge.ts`) and tells the core only which
//! panel it shows (`selected`), while a panel not shown stays attached and keeps receiving - so
//! the shell's `deliver` stays the place that drops a message no panel takes.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rb_engine::ViewId;

use crate::cdp::lock;

/// Messages one plugin's page script in one view may send at once.
pub const BURST: u32 = 1024;
/// Messages a second the bucket refills with.
pub const PER_SECOND: u32 = 512;
/// At most one log line a plugin in this time.
pub const LOG_EVERY: Duration = Duration::from_secs(60);
/// Buckets kept before the full ones - the same as a fresh one - are forgotten.
pub(crate) const MAX_KEPT: usize = 256;

/// What one message costs: the time the bucket takes to refill it.
const COST: Duration = Duration::from_nanos(1_000_000_000 / PER_SECOND as u64);
/// A full bucket, as refill time.
const CAPACITY: Duration = Duration::from_nanos(1_000_000_000 / PER_SECOND as u64 * BURST as u64);

/// One plugin's page script in one view.
#[derive(Debug)]
struct Bucket {
    /// The messages it may still send, as the time they took to refill.
    credit: Duration,
    at: Instant,
}

impl Bucket {
    fn credit_at(&self, now: Instant) -> Duration {
        self.credit
            .saturating_add(now.saturating_duration_since(self.at))
            .min(CAPACITY)
    }
}

/// The drops of one plugin.
#[derive(Debug, Default)]
struct Dropped {
    total: u64,
    /// Since the last log line.
    unlogged: u64,
    logged: Option<Instant>,
}

/// The buckets of a window's plugins.
#[derive(Debug, Default)]
pub struct EmitRate {
    buckets: Mutex<HashMap<(String, ViewId), Bucket>>,
    dropped: Mutex<HashMap<String, Dropped>>,
}

impl EmitRate {
    /// Whether a message of `plugin`'s page script in `view` may go to the shell now; a drop is
    /// counted and logged.
    pub fn admit(&self, plugin: &str, view: ViewId) -> bool {
        self.admit_at(plugin, view, Instant::now())
    }

    pub(crate) fn admit_at(&self, plugin: &str, view: ViewId, now: Instant) -> bool {
        let admitted = {
            let mut buckets = lock(&self.buckets);
            if buckets.len() > MAX_KEPT {
                buckets.retain(|_, bucket| bucket.credit_at(now) < CAPACITY);
            }
            let bucket = buckets.entry((plugin.to_owned(), view)).or_insert(Bucket {
                credit: CAPACITY,
                at: now,
            });
            let credit = bucket.credit_at(now);
            bucket.at = now;
            if credit >= COST {
                bucket.credit = credit.saturating_sub(COST);
                true
            } else {
                bucket.credit = credit;
                false
            }
        };
        if !admitted {
            self.note_drop_at(plugin, now);
        }
        admitted
    }

    /// Counts one dropped message of `plugin`; whether it was logged (the first of a
    /// [`LOG_EVERY`]).
    pub(crate) fn note_drop_at(&self, plugin: &str, now: Instant) -> bool {
        rb_util::perf::record(rb_util::perf::names::PLUGIN_EMIT_DROPPED, Duration::ZERO);
        let mut dropped = lock(&self.dropped);
        let entry = dropped.entry(plugin.to_owned()).or_default();
        entry.total = entry.total.saturating_add(1);
        entry.unlogged = entry.unlogged.saturating_add(1);
        let due = entry
            .logged
            .is_none_or(|logged| now.saturating_duration_since(logged) >= LOG_EVERY);
        if due {
            tracing::warn!(
                plugin_id = plugin,
                dropped = entry.unlogged,
                "a plugin's page messages to its panels were dropped over the rate limit"
            );
            entry.unlogged = 0;
            entry.logged = Some(now);
        }
        due
    }

    /// The messages of `plugin` dropped so far.
    pub fn dropped(&self, plugin: &str) -> u64 {
        lock(&self.dropped)
            .get(plugin)
            .map_or(0, |entry| entry.total)
    }

    /// The buckets kept now.
    #[cfg(test)]
    pub(crate) fn kept(&self) -> usize {
        lock(&self.buckets).len()
    }
}

#[cfg(test)]
#[path = "runtime_emit_tests.rs"]
mod tests;
