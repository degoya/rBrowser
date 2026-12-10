//! The config documents of `view.set_engine`: a breakpoint's `engine` and `iosDevice` written
//! into a config file's JSON, the breakpoint and engine read back from the merged config, and
//! the status bar's notice after the write. Pure: no core, no file system.

use rb_config::{EngineKind, Layout, PresetFile, ProjectConfig};
use rb_engine::ViewInfo;
use rb_ipc::NotificationLevel;
use serde_json::{Value, json};

use super::{SHADOWED_KEY, WRITTEN_KEY};
use crate::breakpoint_keys::engine_pick::config_name;

/// Writes `device` as the `iosDevice` of `breakpoint` into a config file's JSON `document`;
/// a file without the breakpoint's entry gets one with only `id` and `iosDevice` (the merge
/// joins it with the other file's entry by id).
pub fn patch_ios_device(document: &mut Value, breakpoint: &str, device: &str) {
    if !document.is_object() {
        *document = json!({});
    }
    let Some(object) = document.as_object_mut() else {
        return;
    };
    let breakpoints = object
        .entry("breakpoints".to_owned())
        .or_insert_with(|| json!([]));
    if !breakpoints.is_array() {
        *breakpoints = json!([]);
    }
    let Some(list) = breakpoints.as_array_mut() else {
        return;
    };
    match list
        .iter_mut()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(breakpoint))
    {
        Some(Value::Object(entry)) => {
            entry.insert("iosDevice".to_owned(), Value::from(device));
        }
        Some(_) => {}
        None => list.push(json!({ "id": breakpoint, "iosDevice": device })),
    }
}

/// The breakpoint of the config that carries the engine of a view: the one it shows, else its
/// cell's; `None` when neither is in the config (a device preset in a cell-less view).
pub fn breakpoint_for(config: &ProjectConfig, info: &ViewInfo) -> Option<String> {
    [info.breakpoint.as_deref(), info.cell_breakpoint.as_deref()]
        .into_iter()
        .flatten()
        .find(|id| {
            config
                .breakpoints
                .iter()
                .any(|breakpoint| breakpoint.id == *id)
        })
        .map(str::to_owned)
}

/// The engine `config` gives `breakpoint` (`config.local.json` merged over `config.json`);
/// `None` when it has no such breakpoint.
pub fn effective_engine(config: &ProjectConfig, breakpoint: &str) -> Option<EngineKind> {
    config
        .breakpoints
        .iter()
        .find(|known| known.id == breakpoint)
        .map(|known| known.engine)
}

/// The status bar's notice after a write into `file`: "runs on ... from now on" when the read
/// config `changed` the engine, the warning when it did not - only a `config.local.json` entry
/// can shadow a write into `config.json`; `None` for a local write that did not take (nothing
/// shadows that file, so the warning would be false).
pub fn notice_for(changed: bool, file: PresetFile) -> Option<(NotificationLevel, &'static str)> {
    match (changed, file) {
        (true, _) => Some((NotificationLevel::Info, WRITTEN_KEY)),
        (false, PresetFile::Project) => Some((NotificationLevel::Warning, SHADOWED_KEY)),
        (false, PresetFile::Local) => None,
    }
}

/// Writes `engine` as the engine of `breakpoint` into a config file's JSON `document`: the
/// breakpoint's entry gets `engine` (or is added with only `id` and `engine` - the merge joins
/// it with the project file's entry by id), and `cells` - the computed grid - goes into `layout`
/// when the document has no cells of its own.
pub fn patch_document(
    document: &mut Value,
    breakpoint: &str,
    engine: EngineKind,
    cells: Option<&Layout>,
) {
    if !document.is_object() {
        *document = json!({});
    }
    let engine = Value::from(config_name(engine));
    let Some(object) = document.as_object_mut() else {
        return;
    };
    let breakpoints = object
        .entry("breakpoints".to_owned())
        .or_insert_with(|| json!([]));
    if !breakpoints.is_array() {
        *breakpoints = json!([]);
    }
    if let Some(list) = breakpoints.as_array_mut() {
        match list
            .iter_mut()
            .find(|item| item.get("id").and_then(Value::as_str) == Some(breakpoint))
        {
            Some(Value::Object(entry)) => {
                entry.insert("engine".to_owned(), engine);
            }
            Some(_) => {}
            None => list.push(json!({ "id": breakpoint, "engine": engine })),
        }
    }
    let Some(cells) = cells else {
        return;
    };
    let layout = object
        .entry("layout".to_owned())
        .or_insert_with(|| json!({}));
    if !layout.is_object() {
        *layout = json!({});
    }
    let has_cells = layout
        .get("cells")
        .and_then(Value::as_array)
        .is_some_and(|cells| !cells.is_empty());
    if has_cells {
        return;
    }
    if let (Some(layout), Ok(Value::Object(computed))) =
        (layout.as_object_mut(), serde_json::to_value(cells))
    {
        for key in ["columns", "rows", "cells"] {
            if let Some(value) = computed.get(key) {
                layout.insert(key.to_owned(), value.clone());
            }
        }
    }
}
