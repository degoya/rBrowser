//! Which region each of a version's [`MAX_REGIONS`] cache slots holds (RB-099-24): the index
//! `chunks/<hash>/regions/index`, one line `<slot> <left>-<top>-<right>-<bottom>` per cut region,
//! the oldest first. The plugin deletes nothing, so a version's regions are bounded by reusing
//! slots: a new region takes a free slot, else the oldest one - forgotten first (its line gone,
//! its length unset), so nothing answers from it while it is cut again, and recorded as the
//! newest once its cut is complete. New tiles always load; an old one is cut again when asked.

use rb_plugin_api::PluginHost;

use crate::cache::{self, CHUNKS_DIR, MAX_REGIONS, REGIONS_DIR};
use crate::paths::OWN_ROOT;

/// The index file in a version's regions folder.
const INDEX_FILE: &str = "index";

fn index_path(hash: &str) -> String {
    format!("{CHUNKS_DIR}/{hash}/{REGIONS_DIR}/{INDEX_FILE}")
}

/// Whether `name` is a region's name: four numbers joined by `-`.
#[must_use]
pub fn name_ok(name: &str) -> bool {
    let sides: Vec<&str> = name.split('-').collect();
    sides.len() == 4
        && sides.iter().all(|side| {
            !side.is_empty() && side.len() <= 10 && side.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// The index of the version `hash`, oldest first; lines that do not read are left out, as is a
/// slot named twice after its first line.
fn entries(host: &mut dyn PluginHost, hash: &str) -> Vec<(usize, String)> {
    let Ok(bytes) = host.project_read(&format!("{OWN_ROOT}{}", index_path(hash))) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut out: Vec<(usize, String)> = Vec::new();
    for line in text.lines() {
        let Some((slot, name)) = line.split_once(' ') else {
            continue;
        };
        let Ok(slot) = slot.parse::<usize>() else {
            continue;
        };
        if slot < MAX_REGIONS && name_ok(name) && !out.iter().any(|(used, _)| *used == slot) {
            out.push((slot, name.to_owned()));
        }
    }
    out
}

fn write(host: &mut dyn PluginHost, hash: &str, entries: &[(usize, String)]) -> bool {
    let text: String = entries
        .iter()
        .map(|(slot, name)| format!("{slot} {name}\n"))
        .collect();
    match host.out_write(&index_path(hash), text.as_bytes()) {
        Ok(()) => true,
        Err(failure) => {
            let code = failure.code.clone().unwrap_or_default();
            host.log("warn", &format!("region index not written: {code}"));
            false
        }
    }
}

/// The cache key of the region `name` of the version `hash`, when a slot holds it.
pub fn find(host: &mut dyn PluginHost, hash: &str, name: &str) -> Option<String> {
    if !cache::hash_ok(hash) || !name_ok(name) {
        return None;
    }
    entries(host, hash)
        .into_iter()
        .find(|(_, held)| held == name)
        .map(|(slot, _)| cache::slot_key(hash, slot))
}

/// A slot to cut the region `name` of the version `hash` into: a free one, else the oldest,
/// forgotten before it is handed out. The cache key and the slot; `None` when the version is not
/// cut or the index cannot be written.
pub fn claim(host: &mut dyn PluginHost, hash: &str, name: &str) -> Option<(String, usize)> {
    if !name_ok(name) || !cache::is_cut(host, hash) {
        return None;
    }
    let mut kept = entries(host, hash);
    kept.retain(|(_, held)| held != name);
    let slot = match (0..MAX_REGIONS).find(|slot| !kept.iter().any(|(used, _)| used == slot)) {
        Some(free) => free,
        None => kept.remove(0).0,
    };
    let key = cache::slot_key(hash, slot);
    if !write(host, hash, &kept) || !cache::forget(host, &key) {
        return None;
    }
    Some((key, slot))
}

/// Records that `slot` of the version `hash` holds the region `name`, as the newest.
pub fn record(host: &mut dyn PluginHost, hash: &str, name: &str, slot: usize) -> bool {
    let mut kept = entries(host, hash);
    kept.retain(|(used, held)| *used != slot && held != name);
    kept.push((slot, name.to_owned()));
    write(host, hash, &kept)
}

#[cfg(test)]
#[path = "slots_tests.rs"]
mod tests;
