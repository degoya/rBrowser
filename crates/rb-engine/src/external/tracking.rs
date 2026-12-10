//! Where the person left an external window (RB-100-63, a child of `manager`). The engines say
//! nothing when a window is moved, so the app looks at the windows of their own now and then
//! ([`ExternalWindows::poll_windows`]). A move by the person is a change between two looks at a
//! window the app did not place meanwhile: every placement of the app - a new window, arrange,
//! into or out of its cell, a window built anew - starts the looks again
//! ([`ExternalWindows::placed_by_app`]), and only a rectangle seen twice alike after it is the
//! baseline a change is measured against. So where Safari keeps its size, Firefox clamps a
//! window or the app moves one out of its cell is never taken for the person's choice. A moved
//! window is its view's window from then on - a restart opens it there - and the remembered
//! rectangle of its engine and breakpoint (`remember`), which the app keeps for its next start.

use std::sync::Arc;
use std::time::Duration;

use rb_config::EngineKind;
use rb_util::lock;

use super::ExternalWindows;
use crate::ViewId;
use crate::engine::ViewHandle;
use crate::external::WindowRect;

/// How long one window may take to say where it is; a slower one is skipped this round.
pub const READ_TIMEOUT: Duration = Duration::from_secs(1);

/// The key of a remembered window: its engine and its breakpoint (`firefox:phone`).
pub fn remember_key(engine: EngineKind, breakpoint: &str) -> String {
    format!("{}:{breakpoint}", engine.name())
}

/// What the looks at one window saw since the app last placed it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Sighting {
    /// Counts the app's placements: a look begun before the latest one is dropped.
    epoch: u64,
    /// The rectangle seen last.
    last: Option<WindowRect>,
    /// `last` was seen twice alike: a change from it is the person's.
    settled: bool,
}

impl Sighting {
    /// One more look saw `rect`; answers whether the person moved the window.
    fn saw(&mut self, rect: WindowRect) -> bool {
        match self.last {
            None => {
                self.last = Some(rect);
                false
            }
            Some(last) if last == rect => {
                self.settled = true;
                false
            }
            Some(_) => {
                self.last = Some(rect);
                self.settled
            }
        }
    }
}

impl ExternalWindows {
    /// The app places `view`'s window (it opens, is arranged, goes into or out of its cell, is
    /// built anew): what the next looks see is its doing, not the person's. Call it before the
    /// placement is queued.
    pub fn placed_by_app(&self, view: ViewId) {
        let mut seen = lock(&self.seen);
        let sighting = seen.entry(view).or_default();
        *sighting = Sighting {
            epoch: sighting.epoch.wrapping_add(1),
            ..Sighting::default()
        };
    }

    /// Looks at every running window of its own at once, each with [`READ_TIMEOUT`]; one the
    /// person moved or sized is its view's rectangle and its engine's and breakpoint's
    /// remembered one from now on. A window in its cell, one `skip` names (asked into its
    /// cell, RB-080-39) - before and after the look -, one covering a whole monitor (full
    /// screen, maximised) and one whose engine cannot tell are left alone. Answers each
    /// [`remember_key`] whose rectangle changed, for the app to keep.
    pub async fn poll_windows<F>(&self, skip: F) -> Vec<(String, WindowRect)>
    where
        F: Fn(ViewId) -> bool + Send + Sync,
    {
        let mut looks = Vec::new();
        for (view, handle) in self.arranged() {
            if skip(view) {
                continue;
            }
            let epoch = lock(&self.seen).entry(view).or_default().epoch;
            let reading = handle.clone();
            let look = self.runtime.spawn(async move {
                tokio::time::timeout(READ_TIMEOUT, reading.window_rect()).await
            });
            looks.push((view, handle, epoch, look));
        }
        let mut changed = Vec::new();
        for (view, handle, epoch, look) in looks {
            let rect = match look.await {
                Ok(Ok(Ok(Some(rect)))) => rect,
                Ok(Ok(Ok(None))) => continue,
                Ok(Ok(Err(error))) => {
                    tracing::debug!(%view, %error, "where the window is could not be read");
                    continue;
                }
                Ok(Err(_)) => {
                    tracing::debug!(%view, "the window did not say where it is in time");
                    continue;
                }
                Err(error) => {
                    tracing::debug!(%view, %error, "the look at the window ended");
                    continue;
                }
            };
            if let Some(moved) = self.take_look(view, &handle, epoch, rect, &skip) {
                changed.push(moved);
            }
        }
        if !changed.is_empty() {
            self.changed();
        }
        changed
    }

    /// One look at `view` saw `rect`: its key and rectangle when the person moved it.
    fn take_look<F>(
        &self,
        view: ViewId,
        handle: &Arc<dyn ViewHandle>,
        epoch: u64,
        rect: WindowRect,
        skip: &F,
    ) -> Option<(String, WindowRect)>
    where
        F: Fn(ViewId) -> bool,
    {
        // A restart may have replaced the window meanwhile: only the current one counts.
        let current = lock(&self.handles)
            .get(&view)
            .is_some_and(|now| Arc::ptr_eq(now, handle));
        if !current || skip(view) {
            return None;
        }
        let covers_a_monitor = lock(&self.placing)
            .screen
            .monitors
            .iter()
            .any(|area| rect.covers(area));
        if covers_a_monitor {
            return None;
        }
        let mut registry = lock(&self.registry);
        let known = registry.get(view)?;
        if known.embedded {
            return None;
        }
        let key = remember_key(known.engine, &known.breakpoint);
        {
            let mut seen = lock(&self.seen);
            let sighting = seen.entry(view).or_default();
            // The app placed the window while it was looked at: the look shows its doing.
            if sighting.epoch != epoch || !sighting.saw(rect) {
                return None;
            }
        }
        registry.moved(view, rect);
        drop(registry);
        lock(&self.placing).remembered.insert(key.clone(), rect);
        Some((key, rect))
    }
}

#[cfg(test)]
#[path = "tracking_tests.rs"]
mod tests;
