//! Where each breakpoint's pop-out window was (RB-080-14, `popOut.rememberBounds`): its client
//! area in screen DIP, kept in `pop-out.json` under [`rb_config::local_dir`] like the DevTools
//! window's bounds (`crate::devtools::ui_state`). Beside it, in a map of its own, where each
//! external window (Firefox, Safari) was left, by project, engine and breakpoint
//! (`<project>:<engine>:<breakpoint>`) - its outer rectangle, for `engines.external.placement`
//! `remember` (RB-100-63, `crate::engines::window_memory`). Not a setting: it follows the
//! person's hand, and a broken or missing file only means the windows open at their real size
//! again.
//!
//! The commands read the file through a cache (read once per process, warmed off the UI thread
//! at start), and every change goes load-remember-save under one lock, so two windows closed
//! at once both keep their bounds (Charge 10 review L6). Every instance of rBrowser (one per
//! project) shares the file, so a save reads it again and merges its one change into what the
//! others wrote meanwhile; a file that cannot be read or parsed then is never taken for an
//! empty one - the change goes into what this instance read before. The lock is this
//! process's: two instances saving within the same few milliseconds can still lose one of the
//! two changes (the window's next move writes it again).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rb_engine::external::WindowRect;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::bounds::ScreenRect;
use crate::cdp::lock;
pub use crate::devtools::WindowBounds;

/// The file's name under the local folder.
pub const STATE_FILE: &str = "pop-out.json";
/// The most breakpoints kept; a new one beyond drops the first by name.
pub const MAX_ENTRIES: usize = 64;
/// The most external windows kept, over every project together; a new one beyond drops the
/// first by name.
pub const MAX_EXTERNAL: usize = 256;

/// What `pop-out.json` holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PopOutState {
    /// The client area of each breakpoint's window, by breakpoint id.
    pub windows: BTreeMap<String, WindowBounds>,
    /// The outer rectangle of each external window, by `<project>:<engine>:<breakpoint>`
    /// (RB-100-63).
    pub external: BTreeMap<String, WindowBounds>,
}

impl PopOutState {
    /// The client area to open `breakpoint`'s window at, when it is usable.
    pub fn bounds(&self, breakpoint: &str) -> Option<ScreenRect> {
        let bounds = self
            .windows
            .get(breakpoint)
            .filter(|bounds| bounds.usable())?;
        Some(ScreenRect {
            x: bounds.x,
            y: bounds.y,
            width: i32::try_from(bounds.width).ok()?,
            height: i32::try_from(bounds.height).ok()?,
        })
    }

    /// Keeps `client` for `breakpoint`, unless it is unusable (a minimised window).
    pub fn remember(&mut self, breakpoint: &str, client: ScreenRect) {
        let (Ok(width), Ok(height)) = (u32::try_from(client.width), u32::try_from(client.height))
        else {
            return;
        };
        let bounds = WindowBounds {
            x: client.x,
            y: client.y,
            width,
            height,
        };
        keep(&mut self.windows, breakpoint, bounds, MAX_ENTRIES);
    }

    /// The usable external window rectangles of `project`, by `<engine>:<breakpoint>`
    /// (`rb_engine::external::remember_key`).
    pub fn external_rects(&self, project: &str) -> BTreeMap<String, WindowRect> {
        let prefix = format!("{project}:");
        self.external
            .iter()
            .filter(|(_, bounds)| bounds.usable())
            .filter_map(|(key, bounds)| {
                let rect = WindowRect {
                    x: bounds.x,
                    y: bounds.y,
                    width: bounds.width,
                    height: bounds.height,
                };
                Some((key.strip_prefix(&prefix)?.to_owned(), rect))
            })
            .collect()
    }

    /// Keeps `rect` as the external window of `key` (`<project>:<engine>:<breakpoint>`),
    /// unless it is unusable.
    pub fn remember_external(&mut self, key: &str, rect: WindowRect) {
        let bounds = WindowBounds {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        };
        keep(&mut self.external, key, bounds, MAX_EXTERNAL);
    }
}

/// Puts `bounds` into `map` for `key` when usable; a new key beyond `max` drops the first by
/// name.
fn keep(map: &mut BTreeMap<String, WindowBounds>, key: &str, bounds: WindowBounds, max: usize) {
    if !bounds.usable() {
        return;
    }
    if !map.contains_key(key) {
        while map.len() >= max {
            map.pop_first();
        }
    }
    map.insert(key.to_owned(), bounds);
}

/// The file in the local folder; `None` without one.
pub fn default_path() -> Option<PathBuf> {
    rb_config::local_dir().map(|dir| dir.join(STATE_FILE))
}

/// Reads the state at `path`; a missing, unreadable or broken file gives the defaults.
pub fn load(path: &Path) -> PopOutState {
    match read(path) {
        Ok(state) => state.unwrap_or_default(),
        Err(error) => {
            tracing::warn!(%error, "the pop-out windows' bounds were not read; using none");
            PopOutState::default()
        }
    }
}

/// Reads the state at `path`: `None` when there is no file, an error when it cannot be read or
/// parsed. External windows without a project (an older form, `is_external_key`) are dropped.
fn read(path: &Path) -> Result<Option<PopOutState>, rb_config::ConfigError> {
    let value = match rb_config::read_json(path) {
        Ok(value) => value,
        Err(rb_config::ConfigError::Io { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    let mut state = serde_json::from_value::<PopOutState>(value).map_err(|error| {
        rb_config::ConfigError::Parse {
            path: path.to_path_buf(),
            line: error.line(),
            column: error.column(),
            message: error.to_string(),
        }
    })?;
    state.external.retain(|key, _| is_external_key(key));
    Ok(Some(state))
}

/// Whether `key` is `<project>:<engine>:<breakpoint>`, the project as
/// `crate::engines::window_memory::project_key` names it: 16 hex digits or `none`.
fn is_external_key(key: &str) -> bool {
    let mut parts = key.splitn(3, ':');
    let (Some(project), Some(engine), Some(breakpoint)) =
        (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let project_ok = project == "none"
        || (project.len() == 16 && project.bytes().all(|b| b.is_ascii_hexdigit()));
    project_ok && !engine.is_empty() && !breakpoint.is_empty()
}

/// Writes `state` to `path`, creating its folder.
pub fn save(path: &Path, state: &PopOutState) -> Result<(), rb_config::ConfigError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|source| rb_config::ConfigError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
    }
    let value = serde_json::to_value(state).unwrap_or(Value::Null);
    rb_config::write_json(path, &value)
}

/// The state of each file, as read once and changed since.
static CACHE: Mutex<BTreeMap<PathBuf, PopOutState>> = Mutex::new(BTreeMap::new());
/// Held from a change to its write: the writes leave in the order the changes were made.
static WRITE: Mutex<()> = Mutex::new(());

/// Runs `change` on the cached state of `path`, reading the file first when it is not cached;
/// the read happens outside the cache's lock.
fn with_cached<R>(path: &Path, change: impl FnOnce(&mut PopOutState) -> R) -> R {
    let cached = lock(&CACHE).contains_key(path);
    let loaded = (!cached).then(|| load(path));
    let mut cache = lock(&CACHE);
    let state = cache
        .entry(path.to_path_buf())
        .or_insert_with(|| loaded.unwrap_or_default());
    change(state)
}

/// Reads the file at `path` into the cache; for a blocking thread at start.
pub fn warm(path: &Path) {
    with_cached(path, |_| ());
}

/// The client area to open `breakpoint`'s window at, from the cached state of `path`.
pub fn remembered(path: &Path, breakpoint: &str) -> Option<ScreenRect> {
    with_cached(path, |state| state.bounds(breakpoint))
}

/// Keeps `client` for `breakpoint` in the state of `path` and writes the file; off the UI
/// thread. Serialised, so no window's bounds are lost to another's write.
///
/// # Errors
///
/// The file cannot be written.
pub fn remember_and_save(
    path: &Path,
    breakpoint: &str,
    client: ScreenRect,
) -> Result<(), rb_config::ConfigError> {
    change_and_save(path, |state| state.remember(breakpoint, client))
}

/// Applies `change` to the state of `path` as it is on disk now - another instance may have
/// written it since this one read it -, writes it and keeps it as the cache. Without a file,
/// or when it cannot be read or parsed, the change goes into the cache: a file that failed to
/// read is never taken for an empty one. Serialised, so no change is lost to another's write
/// in this process.
fn change_and_save(
    path: &Path,
    change: impl FnOnce(&mut PopOutState),
) -> Result<(), rb_config::ConfigError> {
    let _write = lock(&WRITE);
    let on_disk = match read(path) {
        Ok(state) => state,
        Err(error) => {
            // The kind only: the file's text stays out of the log.
            let parse = matches!(error, rb_config::ConfigError::Parse { .. });
            tracing::warn!(
                parse,
                "pop-out.json could not be read; the change goes into what was read before"
            );
            None
        }
    };
    let mut state = on_disk.unwrap_or_else(|| with_cached(path, |cached| cached.clone()));
    change(&mut state);
    let saved = save(path, &state);
    lock(&CACHE).insert(path.to_path_buf(), state);
    saved
}

/// The external window rectangles of `project`, by `<engine>:<breakpoint>`, from the cached
/// state of `path` (RB-100-63).
pub fn external_windows(path: &Path, project: &str) -> BTreeMap<String, WindowRect> {
    with_cached(path, |state| state.external_rects(project))
}

/// Keeps each `(<engine>:<breakpoint>, rect)` of `moved` as an external window of `project` in
/// the state of `path` and writes the file, merged into what is on disk; off the UI thread,
/// serialised like [`remember_and_save`].
///
/// # Errors
///
/// The file cannot be written.
pub fn remember_external_and_save(
    path: &Path,
    project: &str,
    moved: &[(String, WindowRect)],
) -> Result<(), rb_config::ConfigError> {
    change_and_save(path, |state| {
        for (key, rect) in moved {
            state.remember_external(&format!("{project}:{key}"), *rect);
        }
    })
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
