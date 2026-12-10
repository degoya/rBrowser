//! Whether the page scripts are needed now (RB-100-68): the verdict `"$pages"` of RB-090-37
//! (`docs/plugins.md`, "Page scripts only when needed"). They are while a view shows something of
//! the plugin - the pipette (`pick` until `take`, `stopped` or `stop`), the choice of an element
//! to measure (`choose` until `chosen`, a pipette or its end), the long lines (`lines` until
//! `clear`) or the palette's marks (`mark` until `unmark` or `clear`). The verdict holds for every
//! view at once, so it is one record, not one per view.
//!
//! A component lives for one call, so the record lives in the project:
//! `.rbrowser/out/color-picker/pages.json`, written with `out-write` and read back with
//! `project-read`; `activate` forgets it (nothing shown outlives a start). Where it cannot be read
//! or written (no project) the verdict is `true` - never `false` on a guess. The commands that
//! show something post to the pages, which brings the scripts back; their answers say `true` too.
//!
//! The record errs towards `true`: what a navigation takes out of a view (its lines, marks or
//! pipette) stays recorded until a `clear`, `unmark`, `stop` or the next activation, so the
//! scripts stay in, idle. The component hears of no navigation (the contract has no events), and
//! the start request cannot stand for one: it is also the first call of scripts a post just woke,
//! which brings them that post, and a reset there would take out what the post shows.

use rb_plugin_api::{FailureKind, PluginHost};
use serde_json::{Value, json};

/// The record below the plugin's out folder (`out.write`).
pub const STATE_FILE: &str = "pages.json";
/// The same file from the project root (`project.read`).
pub const STATE_PATH: &str = ".rbrowser/out/color-picker/pages.json";
/// The key of the verdict in an answer (`rb_plugin_host::PAGES_KEY`).
pub const PAGES_KEY: &str = "$pages";

/// What the views show of the plugin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// A pipette runs.
    pub picking: bool,
    /// An element to measure is being chosen.
    pub choosing: bool,
    /// Long lines are marked.
    pub lines: bool,
    /// The elements using palette colours are outlined.
    pub marks: bool,
}

impl Shown {
    /// Anything at all: the page scripts are needed.
    #[must_use]
    pub fn any(self) -> bool {
        self.picking || self.choosing || self.lines || self.marks
    }

    /// Everything: what an unreadable record stands for.
    const ALL: Self = Self {
        picking: true,
        choosing: true,
        lines: true,
        marks: true,
    };

    /// The record as JSON: `{"picking", "choosing", "lines", "marks"}`.
    #[must_use]
    pub fn to_json(self) -> Value {
        json!({
            "picking": self.picking,
            "choosing": self.choosing,
            "lines": self.lines,
            "marks": self.marks,
        })
    }

    /// The record of `bytes`; `None` unless it is an object of the four booleans.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let value: Value = serde_json::from_slice(bytes).ok()?;
        let flag = |key: &str| value.get(key)?.as_bool();
        Some(Self {
            picking: flag("picking")?,
            choosing: flag("choosing")?,
            lines: flag("lines")?,
            marks: flag("marks")?,
        })
    }

    /// The project's record: nothing shown without one, everything where it does not read;
    /// `None` where the project cannot be read (no project, no grant).
    pub fn load(host: &mut dyn PluginHost) -> Option<Self> {
        match host.project_read(STATE_PATH) {
            Ok(bytes) => Some(Self::parse(&bytes).unwrap_or_else(|| {
                host.log(
                    "warn",
                    "color-picker: pages.json is unreadable; the page scripts stay until something ends",
                );
                Self::ALL
            })),
            Err(failure) if failure.kind == FailureKind::NotFound => Some(Self::default()),
            Err(_) => None,
        }
    }

    /// Writes the record; whether it was written.
    pub fn save(self, host: &mut dyn PluginHost) -> bool {
        let bytes = self.to_json().to_string();
        match host.out_write(STATE_FILE, bytes.as_bytes()) {
            Ok(()) => true,
            Err(_) => {
                host.log("debug", "color-picker: pages.json was not written");
                false
            }
        }
    }
}

/// Applies `change` to the record and answers the verdict after it: `true` while anything is
/// shown, and wherever the record cannot be read or written.
pub fn update(host: &mut dyn PluginHost, change: impl FnOnce(&mut Shown)) -> bool {
    let Some(mut shown) = Shown::load(host) else {
        return true;
    };
    change(&mut shown);
    if !shown.save(host) {
        return true;
    }
    shown.any()
}

/// `answer` with the verdict `needed` under [`PAGES_KEY`].
#[must_use]
pub fn with_verdict(mut answer: Value, needed: bool) -> Value {
    if let Some(object) = answer.as_object_mut() {
        object.insert(PAGES_KEY.to_owned(), json!(needed));
    }
    answer
}

/// The page scripts' start request (`{"type": "start"}`, sent by `page/marks.js` once per
/// document): only the verdict. Being the scripts' first call to the host, it also brings them
/// the posts that woke them (a `pick`, `choose`, `lines` or `mark`).
#[must_use]
pub fn start(host: &mut dyn PluginHost) -> Value {
    let needed = Shown::load(host).is_none_or(Shown::any);
    with_verdict(json!({}), needed)
}

/// `activate`: nothing is shown after a start; an old record would keep the scripts in.
pub fn forget(host: &mut dyn PluginHost) {
    if Shown::load(host).is_some_and(|shown| shown != Shown::default()) {
        Shown::default().save(host);
    }
}

#[cfg(test)]
#[path = "demand_tests.rs"]
mod tests;
