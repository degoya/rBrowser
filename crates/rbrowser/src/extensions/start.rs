//! What a start loads: the person's switched-on unpacked folders, each checked before CEF
//! starts and handed to Chromium as `--load-extension` (the Chrome bootstrap's own loader; CEF
//! 156 has no extension API of its own any more), and the Web Store extensions installed under
//! rBrowser's local folder (RB-080-23, [`plan_with_store`]), loaded the same way. What is loaded
//! stays for the instance's life: a change takes effect at the next start ([`needs_restart`]).
//! A folder of the person's list loads only while its files are the ones they confirmed when
//! they added it (RB-100-14, [`super::pin`]); otherwise it is skipped and asks again
//! ([`asks_again`]). Chromium is handed rBrowser's copy of such a folder, never the folder: it
//! reads the files during the whole session ([`with_copies`], [`super::snapshot`]).

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use rb_config::ChromiumExtensionSettings;

use super::folder::{FolderError, Unpacked, check};
use super::pin::{self, Pins};
use super::snapshot;
use super::store::{ExtensionStore, InstalledExtension};

/// Chromium's switch: the folders, separated by commas.
pub const LOAD_SWITCH: &str = "load-extension";

/// The folders of one start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartPlan {
    /// Loaded, in the list's order; the Web Store extensions' folders after the person's.
    pub loaded: Vec<Unpacked>,
    /// Switched on but refused, with the reason.
    pub skipped: Vec<Skipped>,
    /// The Web Store extensions among `loaded`.
    pub web_store: Vec<InstalledExtension>,
    /// What Chromium is handed for each of `loaded`, in its order: the folder itself, until
    /// [`with_copies`] puts rBrowser's copy in the place of each of the person's folders.
    pub load_from: Vec<PathBuf>,
}

/// A folder that is not loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    /// The path as the settings give it.
    pub path: String,
    /// Why.
    pub error: FolderError,
}

impl StartPlan {
    /// The loaded folders as paths.
    pub fn loaded_paths(&self) -> Vec<&str> {
        self.loaded
            .iter()
            .filter_map(|found| found.folder.to_str())
            .collect()
    }
}

/// The plan of `settings` without the Web Store: every switched-on folder checked and held to
/// its pin in `pins`, a folder named twice (letter case aside: Windows paths) loaded once.
pub fn plan(settings: &ChromiumExtensionSettings, pins: &Pins) -> StartPlan {
    plan_with_store(settings, None, pins)
}

/// [`plan`], with the installed Web Store extensions of `store` after the person's folders
/// (none while the extensions are switched off). A Web Store extension is rBrowser's own copy,
/// its signatures checked at the install; it needs no pin.
pub fn plan_with_store(
    settings: &ChromiumExtensionSettings,
    store: Option<&ExtensionStore>,
    pins: &Pins,
) -> StartPlan {
    let mut plan = StartPlan::default();
    let mut seen = Vec::new();
    let mut load = |found: Unpacked| -> bool {
        let key = found.folder.to_string_lossy().to_lowercase();
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
        plan.load_from.push(found.folder.clone());
        plan.loaded.push(found);
        true
    };
    for path in settings.enabled_paths() {
        let checked = check(path).and_then(|found| {
            pin::verify(&found.folder, pins)?;
            Ok(found)
        });
        match checked {
            Ok(found) => {
                load(found);
            }
            Err(error) => plan.skipped.push(Skipped {
                path: path.to_owned(),
                error,
            }),
        }
    }
    if settings.enabled
        && let Some(store) = store
    {
        for installed in store.installed() {
            let Ok(found) = check(&installed.folder.to_string_lossy()) else {
                continue;
            };
            if load(found) {
                plan.web_store.push(installed);
            }
        }
    }
    plan
}

/// [`plan_with_store`] over the default store ([`ExtensionStore::default_root`]) and the
/// person's pins ([`pin::read_default`]). It hashes every switched-on folder: call it off the
/// UI thread (the start calls it before CEF starts).
pub fn current_plan(settings: &ChromiumExtensionSettings) -> StartPlan {
    let store = ExtensionStore::default_root().map(ExtensionStore::new);
    plan_with_store(settings, store.as_ref(), &pin::read_default())
}

/// The copies' locks this instance holds while Chromium may read them.
static HELD: Mutex<Vec<File>> = Mutex::new(Vec::new());

/// The plan a start hands to Chromium: [`current_plan`] with each of the person's folders
/// loaded from its copy ([`with_copies`]), the copies no start uses removed; the copies' locks
/// are kept for the instance's life. Once, before CEF starts.
pub fn launch_plan(settings: &ChromiumExtensionSettings) -> StartPlan {
    let pins = pin::read_default();
    let store = ExtensionStore::default_root().map(ExtensionStore::new);
    let plan = plan_with_store(settings, store.as_ref(), &pins);
    let root = snapshot::default_root();
    let (plan, held) = with_copies(plan, root.as_deref(), &pins);
    if let Some(root) = &root {
        snapshot::prune(root, &plan.load_from);
    }
    rb_util::lock(&HELD).extend(held);
    plan
}

/// `plan` with each of the person's folders handed to Chromium from its copy under `root`
/// ([`snapshot::ensure`]), never from the folder itself; a folder whose copy cannot be made is
/// skipped with the reason, and so is every one without `root`. The Web Store extensions stay
/// as they are (rBrowser's own copies already). Answers the copies' locks: hold them while
/// Chromium may read the copies.
pub fn with_copies(plan: StartPlan, root: Option<&Path>, pins: &Pins) -> (StartPlan, Vec<File>) {
    let StartPlan {
        loaded,
        mut skipped,
        web_store,
        load_from,
    } = plan;
    let mut out = StartPlan {
        web_store,
        ..StartPlan::default()
    };
    let mut held = Vec::new();
    for (found, from) in loaded.into_iter().zip(load_from) {
        if out
            .web_store
            .iter()
            .any(|installed| installed.folder == found.folder)
        {
            out.loaded.push(found);
            out.load_from.push(from);
            continue;
        }
        let copied = match (root, pins.get(&found.folder)) {
            (None, _) => Err(FolderError::CopyFailed(
                "rBrowser has no local folder".to_owned(),
            )),
            (_, None) => Err(FolderError::Unconfirmed),
            (Some(root), Some(pinned)) => snapshot::ensure(root, &found.folder, pinned),
        }
        .and_then(|(copy, lock)| {
            // Chromium's switch separates folders with commas.
            if copy.to_string_lossy().contains(',') {
                Err(FolderError::Comma)
            } else {
                Ok((copy, lock))
            }
        });
        match copied {
            Ok((copy, lock)) => {
                held.push(lock);
                out.loaded.push(found);
                out.load_from.push(copy);
            }
            Err(error) => skipped.push(Skipped {
                path: found.folder.to_string_lossy().into_owned(),
                error,
            }),
        }
    }
    out.skipped = skipped;
    (out, held)
}

/// Whether `folder` waits for the person's word again: `started` skipped it because its files
/// are not the ones they confirmed, and `confirmed_since` (their add since the start) says no.
pub fn asks_again(
    started: &StartPlan,
    folder: &Path,
    confirmed_since: impl Fn(&Path) -> bool,
) -> bool {
    let wanted = folder.to_string_lossy();
    started.skipped.iter().any(|skipped| {
        skipped.error.asks_again() && skipped.path.trim().eq_ignore_ascii_case(wanted.trim())
    }) && !confirmed_since(folder)
}

/// The browser switches of `plan`: `--load-extension=<a>,<b>` of what `load_from` names, none
/// without a folder.
pub fn switches(plan: &StartPlan) -> Vec<(String, Option<String>)> {
    let paths: Vec<&str> = plan
        .load_from
        .iter()
        .filter_map(|path| path.to_str())
        .collect();
    if paths.is_empty() {
        return Vec::new();
    }
    vec![(LOAD_SWITCH.to_owned(), Some(paths.join(",")))]
}

/// Whether `now` loads other folders than `started`: the change waits for a restart.
pub fn needs_restart(started: &StartPlan, now: &StartPlan) -> bool {
    let key = |plan: &StartPlan| -> Vec<String> {
        plan.loaded_paths()
            .iter()
            .map(|path| path.to_lowercase())
            .collect()
    };
    key(started) != key(now)
}

/// The plan this instance started with.
static STARTED: OnceLock<StartPlan> = OnceLock::new();

/// Keeps the plan the browser process started CEF with; once.
pub fn record(plan: StartPlan) {
    for skipped in &plan.skipped {
        tracing::warn!(
            path = %skipped.path,
            code = skipped.error.code(),
            "an extension is not loaded: {}",
            skipped.error
        );
    }
    if !plan.loaded.is_empty() {
        tracing::info!(count = plan.loaded.len(), "Chrome extensions load");
    }
    if STARTED.set(plan).is_err() {
        tracing::debug!("the extensions of the start were recorded twice");
    }
}

/// The plan this instance started with; empty before (and in tests).
pub fn started() -> StartPlan {
    STARTED.get().cloned().unwrap_or_default()
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
