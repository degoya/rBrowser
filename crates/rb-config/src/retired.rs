//! Keys rBrowser no longer reads. A file that still sets one loads as before: the key is
//! dropped before the type check with one warning ([`RETIRED_KEY`]) that names it and says what
//! took its place, and the next save of the file leaves it out. No version step: the rest of
//! the file means what it meant.
//!
//! - `capture.video.format` (RB-090-52): recordings are always WebM (VP9, VP8 where the ffmpeg
//!   has no VP9), which plays in the Videos panel on every platform; an MP4 to share is
//!   exported in the Videos panel.
//!
//! A key that moved takes its value to its new place before that, without a warning
//! ([`move_keys`]); a value already at the new place wins:
//!
//! - `ui.cellLabel.vitals` -> `ui.viewFooter.vitals` (RB-090-71): the label strip's vitals became
//!   the vitals bar under the view; a person who switched them off keeps them off.
//!
//! A list that joined another one moves into it ([`join_lists`]): the list it joins keeps its
//! entries first and gains the old ones it lacks, each once. Loading moves it with one warning
//! ([`JOINED_KEY`]): the project's list it joins now replaces a person's own list there, and
//! the settings show the moved entries only once a save wrote them in place - which every save of
//! a project file does ([`crate::write_config_file`]).
//!
//! - `sitemap.hideSelectors` -> `capture.hideSelectors` (RB-100-43): the sitemap's own selectors
//!   joined the capture-wide list at every capture since RB-080-12; the project config moves them
//!   at loading, so no capture reads the old key.

use serde_json::Value;

use crate::ConfigIssue;

/// The i18n key of a retired key's warning.
pub const RETIRED_KEY: &str = "config.warning.retired_key";

/// The i18n key of a joined list's warning.
pub const JOINED_KEY: &str = "config.warning.joined_list";

/// The retired keys as JSON pointers, each with what took its place.
const RETIRED: [(&str, &str); 1] = [(
    "/capture/video/format",
    "recordings are always WebM, which plays in the Videos panel; export an MP4 there to share \
     one",
)];

/// The moved keys as JSON pointers: the old place, the new one.
const MOVED: [(&str, &str); 1] = [("/ui/cellLabel/vitals", "/ui/viewFooter/vitals")];

/// The joined lists as JSON pointers: the old list, the list it joins, that list's most entries
/// (its schema's bound, so the joined list still loads).
const JOINED: [(&str, &str, usize); 1] =
    [("/sitemap/hideSelectors", "/capture/hideSelectors", 200)];

/// A list [`join_lists`] moved: its old and its new key, dotted (`sitemap.hideSelectors`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Joined {
    /// The key it left.
    pub old: String,
    /// The key it joined.
    pub new: String,
}

/// Moves every joined list `value` sets into the list it joins: that list's entries first, then
/// the old ones it lacks, up to its bound; the lists it moved. A `null` at the new place counts
/// as no list there (the schema allows it, and the old selectors must not be lost to it). Where
/// either side is something else, or the new list's parent no object, nothing moves - the value
/// is not guessed at.
pub fn join_lists(value: &mut Value) -> Vec<Joined> {
    let mut joined = Vec::new();
    for (old, new, max) in JOINED {
        let (Some((old_parent, old_leaf)), Some((new_parent, new_leaf))) =
            (old.rsplit_once('/'), new.rsplit_once('/'))
        else {
            continue;
        };
        let movable = value.pointer(old).is_some_and(Value::is_array)
            && value
                .pointer(new)
                .is_none_or(|list| list.is_array() || list.is_null())
            && value.pointer(new_parent).is_none_or(Value::is_object);
        if !movable {
            continue;
        }
        let Some(Value::Array(moved)) = value
            .pointer_mut(old_parent)
            .and_then(Value::as_object_mut)
            .and_then(|object| object.remove(old_leaf))
        else {
            continue;
        };
        let Some(target) = object_at(value, new_parent) else {
            continue;
        };
        let slot = target
            .entry(new_leaf.to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        if slot.is_null() {
            *slot = Value::Array(Vec::new());
        }
        let Value::Array(list) = slot else {
            continue;
        };
        for item in moved {
            if list.len() >= max {
                break;
            }
            if !list.contains(&item) {
                list.push(item);
            }
        }
        joined.push(Joined {
            old: dotted(old),
            new: dotted(new),
        });
    }
    joined
}

/// The warning that `joined` moved at loading.
pub fn joined_warning(joined: &Joined) -> ConfigIssue {
    let Joined { old, new } = joined;
    ConfigIssue {
        path: format!("/{}", old.replace('.', "/")),
        key: JOINED_KEY.to_owned(),
        message: format!(
            "`{old}` joined `{new}`: the project's `{new}` now holds its entries and replaces \
             your own list there; the next save of the project settings writes them in place"
        ),
    }
}

fn dotted(pointer: &str) -> String {
    pointer.trim_start_matches('/').replace('/', ".")
}

/// Moves every moved key `value` sets to its new place, unless the new place has a value.
pub fn move_keys(value: &mut Value) {
    for (old, new) in MOVED {
        let (Some((old_parent, old_leaf)), Some((new_parent, new_leaf))) =
            (old.rsplit_once('/'), new.rsplit_once('/'))
        else {
            continue;
        };
        let Some(moved) = value
            .pointer_mut(old_parent)
            .and_then(Value::as_object_mut)
            .and_then(|object| object.remove(old_leaf))
        else {
            continue;
        };
        let Some(target) = object_at(value, new_parent) else {
            continue;
        };
        target.entry(new_leaf.to_owned()).or_insert(moved);
    }
}

/// The object at `pointer` in `value`, made where it is missing; `None` where something else
/// stands in the way.
fn object_at<'a>(
    value: &'a mut Value,
    pointer: &str,
) -> Option<&'a mut serde_json::Map<String, Value>> {
    let mut here = value;
    for segment in pointer.split('/').skip(1) {
        here = here
            .as_object_mut()?
            .entry(segment.to_owned())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
    }
    here.as_object_mut()
}

/// Removes every retired key `value` sets; one warning each.
pub fn strip_retired(value: &mut Value) -> Vec<ConfigIssue> {
    let mut warnings = Vec::new();
    for (pointer, instead) in RETIRED {
        let Some((parent, leaf)) = pointer.rsplit_once('/') else {
            continue;
        };
        let removed = value
            .pointer_mut(parent)
            .and_then(Value::as_object_mut)
            .and_then(|object| object.remove(leaf));
        if removed.is_some() {
            let key = pointer.trim_start_matches('/').replace('/', ".");
            warnings.push(ConfigIssue {
                path: pointer.to_owned(),
                key: RETIRED_KEY.to_owned(),
                message: format!("`{key}` is no longer read and was ignored: {instead}"),
            });
        }
    }
    warnings
}

#[cfg(test)]
#[path = "retired_tests.rs"]
mod tests;
