//! The catalogue of the project's saved scripts for MCP (RB-110-21): what `tools/list` offers as
//! `script_<name>` and the generation that tells rb-mcp to list again.
//!
//! A `/mcp` request asks for the [`Catalogue::generation`]; what it depends on - the project, the
//! folder `mcp.scripts.dir`, `mcp.scripts.enabled`, the shell's trust flag, the trust store and
//! a fingerprint of the folder's files (names, sizes, times; the store's content; looked at most
//! once per [`REFRESH`]) - is compared with the last scan's, and a change starts a scan off the
//! request: the files read and parsed ([`super::saved_files::scan`]), the trust decided from the
//! files and the store before and after that read (the shell's flag follows config changes only,
//! and a pull can add a script without one), each valid one's code parsed in the script engine
//! once code mode is on in a trusted workspace (a syntax error is not offered), every file not
//! offered named in the log with its reason. Nothing of a form nobody trusted - no description,
//! no schema - is offered. When the scan ends the generation is one more, so the next
//! answer carries a new tools revision and `rbrowser mcp` sends
//! `notifications/tools/list_changed`. A poll of the folder rather than file events: it works
//! alike on a Windows folder and on a `\\wsl.localhost` share, where events do not arrive.
//!
//! The catalogue only lists. A run reads its script again and checks the trust again from the
//! files ([`script`], [`super::saved_files::read_trusted`]).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use rb_mcp::ToolFailure;
use rb_mcp::scripts::saved::{SavedEntry, SavedScript, SavedScripts};
use rb_util::lock;
use tokio::sync::Notify;

use super::saved_files;
use crate::control::Core;
use crate::flows::gate;

/// How often the folder's files are looked at, at most.
pub const REFRESH: Duration = Duration::from_secs(1);
/// How long a list waits for the scan it started ([`Catalogue::settled`]): the shell's and
/// `script_tools({ saved: true })`'s.
pub const SETTLE: Duration = Duration::from_secs(5);

/// The script engine's parse of a saved script.
#[async_trait]
pub trait SyntaxCheck: Send + Sync + 'static {
    /// `Err(reason)` when `code` does not parse; Ok when it does, or when no engine can tell
    /// (the run says it then).
    async fn check(&self, code: &str) -> Result<(), String>;
}

/// What the offered scripts depend on besides their files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inputs {
    /// The open project.
    pub root: Option<PathBuf>,
    /// `mcp.scripts.dir`.
    pub dir: String,
    /// `mcp.scripts.enabled`.
    pub enabled: bool,
    /// The shell's flag: the workspace is trusted. A scan checks it again from the files.
    pub trusted: bool,
    /// The workspace trust store.
    pub store: Option<PathBuf>,
}

/// What a scan saw.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key {
    inputs: Inputs,
    files: u64,
}

/// A scripts folder and a trust store.
type Looked = (PathBuf, Option<PathBuf>);

#[derive(Default)]
struct State {
    /// The folder and the store last looked at, when, and their fingerprint.
    looked: Option<(Looked, Instant, u64)>,
    /// What the last finished scan saw.
    scanned: Option<Key>,
    scanning: bool,
    generation: u64,
    scripts: SavedScripts,
}

/// The saved scripts of the process's project.
pub struct Catalogue {
    state: Mutex<State>,
    checker: Arc<dyn SyntaxCheck>,
    refresh: Duration,
    /// Woken when a scan ends ([`Catalogue::settled`]).
    ended: Notify,
}

impl Catalogue {
    /// A catalogue whose scans parse with `checker` and look at the folder at most every
    /// `refresh`.
    #[must_use]
    pub fn new(checker: Arc<dyn SyntaxCheck>, refresh: Duration) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State::default()),
            checker,
            refresh,
            ended: Notify::new(),
        })
    }

    /// What the last scan found.
    #[must_use]
    pub fn scripts(&self) -> SavedScripts {
        lock(&self.state).scripts.clone()
    }

    /// The generation now; starts a scan on the runtime of the caller when `inputs` or the
    /// folder's files changed since the last one (none without a runtime).
    pub fn generation(self: &Arc<Self>, inputs: Inputs) -> u64 {
        let files = self.files(&inputs);
        let key = Key { inputs, files };
        let mut state = lock(&self.state);
        if state.scanned.as_ref() != Some(&key)
            && !state.scanning
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            state.scanning = true;
            let catalogue = Arc::clone(self);
            runtime.spawn(async move { catalogue.scan(key).await });
        }
        state.generation
    }

    /// The fingerprint of the folder and the trust store of `inputs`, looked at again after
    /// [`Catalogue::refresh`]: a decision granted or taken back scans again.
    fn files(&self, inputs: &Inputs) -> u64 {
        let Some(folder) = inputs
            .root
            .as_deref()
            .and_then(|root| saved_files::scripts_dir(root, &inputs.dir).ok())
        else {
            return 0;
        };
        let looked = (folder, inputs.store.clone());
        if let Some((seen, at, files)) = &lock(&self.state).looked
            && *seen == looked
            && at.elapsed() < self.refresh
        {
            return *files;
        }
        let mut hasher = DefaultHasher::new();
        saved_files::fingerprint(&looked.0).hash(&mut hasher);
        store_fingerprint(looked.1.as_deref()).hash(&mut hasher);
        let files = hasher.finish();
        lock(&self.state).looked = Some((looked, Instant::now(), files));
        files
    }

    /// [`Catalogue::generation`], and when that starts a scan or one runs, the generation once
    /// it ended - waiting at most `patience` - so a list shown now is not the one before the
    /// change (RB-100-69). The look at the folder, its files and the trust store runs on the
    /// blocking pool (slow on a `\\wsl.localhost` share; the pool's threads carry the runtime, so
    /// a scan still starts); the caller's worker only awaits the scan's end.
    pub async fn settled(self: &Arc<Self>, inputs: Inputs, patience: Duration) -> u64 {
        let catalogue = Arc::clone(self);
        let Ok(started) = tokio::task::spawn_blocking(move || catalogue.generation(inputs)).await
        else {
            return lock(&self.state).generation;
        };
        self.after_scan(started, patience).await
    }

    /// The generation once no scan runs, waiting at most `patience` (`started` when it ran out);
    /// never looks at the folder.
    async fn after_scan(&self, started: u64, patience: Duration) -> u64 {
        let ended = async {
            loop {
                let notified = self.ended.notified();
                tokio::pin!(notified);
                // Registered before the look, so a scan ending in between still wakes it.
                notified.as_mut().enable();
                if !lock(&self.state).scanning {
                    return;
                }
                notified.await;
            }
        };
        if tokio::time::timeout(patience, ended).await.is_err() {
            return started;
        }
        lock(&self.state).generation
    }

    async fn scan(&self, key: Key) {
        let scripts = self.read(&key.inputs).await;
        {
            let mut state = lock(&self.state);
            state.scripts = scripts;
            state.scanned = Some(key);
            state.generation = state.generation.wrapping_add(1);
            state.scanning = false;
        }
        self.ended.notify_waiters();
    }

    async fn read(&self, inputs: &Inputs) -> SavedScripts {
        let (found, trusted) = match inputs.root.clone() {
            Some(root) => {
                let dir = inputs.dir.clone();
                let store = inputs.store.clone();
                let flag = inputs.trusted;
                tokio::task::spawn_blocking(move || {
                    scan_trusted(&root, &dir, store.as_deref(), flag)
                })
                .await
                .unwrap_or_default()
            }
            None => (Vec::new(), false),
        };
        let mut entries = Vec::with_capacity(found.len());
        for (mut entry, code) in found {
            if inputs.enabled
                && trusted
                && entry.head.is_ok()
                && let Some(code) = code.as_deref()
                && let Err(reason) = self.checker.check(code).await
            {
                entry.head = Err(reason);
            }
            if let Err(reason) = &entry.head {
                tracing::warn!(
                    file = entry.path.as_str(),
                    %reason,
                    "a saved script is not offered over MCP"
                );
            }
            entries.push(entry);
        }
        SavedScripts {
            enabled: inputs.enabled,
            trusted,
            entries,
        }
    }
}

/// The scripts of the folder `dir` of `root`, and whether the workspace is trusted in the form
/// read: the shell's `flag` and the store at `store`, checked before and after the read, so a
/// file added in between is not offered on an older decision.
fn scan_trusted(
    root: &Path,
    dir: &str,
    store: Option<&Path>,
    flag: bool,
) -> (Vec<(SavedEntry, Option<String>)>, bool) {
    let before = if flag {
        gate::trusted_hash(root, store).ok()
    } else {
        None
    };
    let found = saved_files::scan(root, dir);
    let trusted = before.is_some_and(|hash| gate::still_trusted(root, store, &hash).is_ok());
    (found, trusted)
}

/// A value that changes with the content of the trust store at `store`.
fn store_fingerprint(store: Option<&Path>) -> u64 {
    let mut hasher = DefaultHasher::new();
    store
        .and_then(|path| std::fs::read(path).ok())
        .hash(&mut hasher);
    hasher.finish()
}

/// The process's catalogue, its scans parsed in the script engine.
pub fn catalogue() -> &'static Arc<Catalogue> {
    static CATALOGUE: OnceLock<Arc<Catalogue>> = OnceLock::new();
    CATALOGUE.get_or_init(|| Catalogue::new(super::scripts::checker(), REFRESH))
}

/// What the offered scripts of `core` depend on now.
#[must_use]
pub fn inputs(core: &Core) -> Inputs {
    let scripts = core.user_settings().mcp.scripts;
    let host = core.host();
    Inputs {
        root: host.project_root(),
        dir: scripts.dir,
        enabled: scripts.enabled,
        trusted: host.shell_state().trusted,
        store: crate::trust::store_path(core),
    }
}

/// Waits, at most [`SETTLE`], for the scan a change of `core`'s saved scripts started, so
/// [`Catalogue::scripts`] read after it is not the list before the change (`script_tools({
/// saved: true })`, RB-100-69): the inputs looked up and the folder looked at on the blocking
/// pool, only the wait on the caller's worker.
pub async fn settle(core: Option<Arc<Core>>) {
    let Some(core) = core else {
        return;
    };
    let Ok(now) = tokio::task::spawn_blocking(move || inputs(&core)).await else {
        return;
    };
    catalogue().settled(now, SETTLE).await;
}

/// The saved script `name` of `core`'s project to run now, read and checked off the async
/// workers ([`saved_files::read_trusted`]).
///
/// # Errors
///
/// No window or project, or the refusal of [`saved_files::read_trusted`].
pub async fn script(core: Option<Arc<Core>>, name: &str) -> Result<SavedScript, ToolFailure> {
    let core =
        core.ok_or_else(|| ToolFailure::new("window.closed", crate::commands::WINDOW_CLOSED))?;
    let root = core.host().project_root().ok_or_else(|| {
        ToolFailure::new(
            rb_mcp::scripts::saved::NOT_FOUND,
            "no project is open, so there are no saved scripts",
        )
    })?;
    let dir = core.user_settings().mcp.scripts.dir;
    let store = crate::trust::store_path(&core);
    let name = name.to_owned();
    tokio::task::spawn_blocking(move || {
        saved_files::read_trusted(&root, &dir, store.as_deref(), &name)
    })
    .await
    .map_err(|_| ToolFailure::new("mcp.internal", "the read of the script did not finish"))?
}

#[cfg(test)]
#[path = "saved_scripts_tests.rs"]
mod tests;
