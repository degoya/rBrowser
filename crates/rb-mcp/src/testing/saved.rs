//! The fake's saved scripts (RB-110-21): a catalogue set by the test, its generation one more
//! with each change, and the code each script runs (the JSON program of [`super::FakeScripts`]);
//! a scan still running, whose catalogue is there only once a reader waited for it (RB-100-69).

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use rb_util::lock;

use crate::backend::ToolFailure;
use crate::scripts::saved::{SavedScript, SavedScripts, UNTRUSTED};

/// The saved scripts the fake lists and runs.
#[derive(Debug, Default)]
pub struct SavedSlot {
    scripts: Mutex<SavedScripts>,
    code: Mutex<BTreeMap<String, String>>,
    generation: AtomicU64,
    /// What the scan still running will find.
    scanning: Mutex<Option<SavedScripts>>,
}

impl SavedSlot {
    /// The catalogue from now on, with the code of each script by name.
    pub fn set(&self, scripts: SavedScripts, code: &[(&str, &str)]) {
        *lock(&self.scripts) = scripts;
        *lock(&self.code) = code
            .iter()
            .map(|(name, code)| ((*name).to_owned(), (*code).to_owned()))
            .collect();
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    /// A scan runs that will find `scripts`: [`SavedSlot::scripts`] answers them only after
    /// [`SavedSlot::settle`].
    pub fn scanning(&self, scripts: SavedScripts) {
        *lock(&self.scanning) = Some(scripts);
    }

    /// The running scan ends: its catalogue is the one now.
    pub fn settle(&self) {
        if let Some(scripts) = lock(&self.scanning).take() {
            *lock(&self.scripts) = scripts;
            self.generation.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// The catalogue now.
    #[must_use]
    pub fn scripts(&self) -> SavedScripts {
        lock(&self.scripts).clone()
    }

    /// One more with every [`SavedSlot::set`].
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    /// The script `name` as the app hands it out: unknown or invalid is not found, an
    /// untrusted workspace is refused.
    ///
    /// # Errors
    ///
    /// `scripts.not_found` or `scripts.untrusted`.
    pub fn script(&self, name: &str) -> Result<SavedScript, ToolFailure> {
        let scripts = self.scripts();
        let head = scripts
            .entries
            .iter()
            .find(|entry| entry.name == name)
            .and_then(|entry| entry.head.clone().ok())
            .ok_or_else(|| ToolFailure::new("scripts.not_found", "no such saved script"))?;
        if !scripts.trusted {
            return Err(ToolFailure::new(UNTRUSTED, "the workspace is not trusted"));
        }
        let code = lock(&self.code).get(name).cloned().unwrap_or_default();
        Ok(SavedScript {
            name: name.to_owned(),
            head,
            code,
        })
    }
}
