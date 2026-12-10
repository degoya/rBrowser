//! `script_tools` (RB-110-21): the `rb.*` signatures of the session's tools a script needs, found
//! by words or by name, so `script_run`'s description no longer carries every tool's signature -
//! only the [`COMMON`] ones ([`super::signatures::description`]).
//!
//! A tool matches a word by its name (the whole name, a part between `_`, or anywhere in it)
//! and, weaker, by its description; the best [`MAX_RESULTS`] come back, best first, then by
//! name. Left out are `script_run` and the saved scripts, which a script cannot call
//! (`script.recursion`). With `saved: true` the answer also names the project's saved scripts
//! with their state ([`super::saved_list`], RB-100-69), so an agent learns why its
//! `script_<name>` is missing.

use rmcp::model::Tool;
use serde::Serialize;
use serde_json::{Map, Value};

use super::TOOL;
use super::saved::SavedScripts;
use super::saved_list::{self, SavedList};
use super::saved_route::is_core;
use crate::tools::plugins::PluginToolInfo;

/// The tool.
pub const SEARCH_TOOL: &str = "script_tools";
/// The most tools one answer holds.
pub const MAX_RESULTS: usize = 20;
/// The longest short description, in characters.
const MAX_SUMMARY: usize = 160;

/// The core tools whose signatures `script_run`'s description keeps: what a code-mode script
/// over many views does most - find the views, load a page, act on it, read it back (DOM,
/// script, image) and collect what went wrong. Everything else is one `script_tools` away.
pub const COMMON: [&str; 12] = [
    "views_list",
    "navigate",
    "reload",
    "click",
    "type",
    "scroll",
    "evaluate",
    "snapshot",
    "screenshot",
    "console_logs",
    "errors",
    "network_requests",
];

/// One tool as `script_tools` answers it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    /// The tool's name.
    pub name: String,
    /// `rb.<name>({ a, b? })`.
    pub signature: String,
    /// The first sentence of its description, cut at 160 characters.
    pub description: String,
    /// Each argument with its type; an optional one's name ends with `?`.
    pub params: Map<String, Value>,
}

/// The answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Answer {
    /// The tools found, best first.
    pub tools: Vec<Found>,
    /// How many more matched than [`MAX_RESULTS`].
    pub more: usize,
    /// The `names` asked for that are no tool a script can call.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<String>,
    /// The project's saved scripts with their state, asked for with `saved: true` (RB-100-69).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved: Option<SavedList>,
}

impl Answer {
    /// This answer with the saved scripts of `saved` and their state beside it, a name of
    /// `plugins` or of a core tool a conflict ([`saved_list::answer`]).
    #[must_use]
    pub fn with_saved(mut self, saved: &SavedScripts, plugins: &[PluginToolInfo]) -> Self {
        self.saved = Some(saved_list::answer(saved, plugins));
        self
    }
}

/// Whether a script may call `tool`: not `script_run`, not a saved script.
#[must_use]
pub fn callable(tool: &str) -> bool {
    tool != TOOL && (super::saved::name_of_tool(tool).is_none() || is_core(tool))
}

/// The tools of `tools` named in `names`, then those matching the words of `query`, at most
/// [`MAX_RESULTS`].
#[must_use]
pub fn search(tools: &[Tool], query: &str, names: &[String]) -> Answer {
    let tools: Vec<&Tool> = tools.iter().filter(|tool| callable(&tool.name)).collect();
    let mut picked: Vec<&Tool> = Vec::new();
    let mut unknown = Vec::new();
    for name in names {
        match tools.iter().find(|tool| tool.name == *name) {
            Some(tool) if !picked.iter().any(|seen| seen.name == tool.name) => picked.push(tool),
            Some(_) => {}
            None => unknown.push(name.clone()),
        }
    }
    let words = words(query);
    let mut ranked: Vec<(u32, &Tool)> = tools
        .iter()
        .filter(|tool| !picked.iter().any(|seen| seen.name == tool.name))
        .map(|tool| (score(tool, query, &words), *tool))
        .filter(|(score, _)| *score > 0)
        .collect();
    ranked.sort_by(|(a, first), (b, second)| b.cmp(a).then_with(|| first.name.cmp(&second.name)));
    picked.extend(ranked.into_iter().map(|(_, tool)| tool));
    let more = picked.len().saturating_sub(MAX_RESULTS);
    picked.truncate(MAX_RESULTS);
    Answer {
        tools: picked.into_iter().map(found).collect(),
        more,
        unknown,
        saved: None,
    }
}

/// The lower-case words of `query`.
fn words(query: &str) -> Vec<String> {
    query
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// How well `tool` matches: the whole query as its name most, a word as its name, as a part of
/// it or inside it less, a word in its description least.
fn score(tool: &Tool, query: &str, words: &[String]) -> u32 {
    let name = tool.name.to_lowercase();
    let description = tool
        .description
        .as_deref()
        .unwrap_or_default()
        .to_lowercase();
    let mut score = if name == query.trim().to_lowercase() {
        100
    } else {
        0
    };
    for word in words {
        score += if name == *word {
            20
        } else if name.split('_').any(|part| part == word) {
            10
        } else if name.contains(word.as_str()) {
            5
        } else {
            0
        };
        if description.contains(word.as_str()) {
            score += 1;
        }
    }
    score
}

fn found(tool: &Tool) -> Found {
    Found {
        name: tool.name.to_string(),
        signature: super::signatures::signature(tool),
        description: summary(tool.description.as_deref().unwrap_or_default()),
        params: params(&tool.input_schema),
    }
}

/// The first sentence of `description`, at most [`MAX_SUMMARY`] characters.
fn summary(description: &str) -> String {
    let sentence = description
        .split_once(". ")
        .map_or(description, |(first, _)| first)
        .trim_end_matches('.');
    if sentence.chars().count() <= MAX_SUMMARY {
        return format!("{sentence}.");
    }
    let cut: String = sentence.chars().take(MAX_SUMMARY - 3).collect();
    format!("{}...", cut.trim_end())
}

/// Each property of `schema` with its type; an optional one as `name?`.
fn params(schema: &Map<String, Value>) -> Map<String, Value> {
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return Map::new();
    };
    properties
        .iter()
        .map(|(name, property)| {
            let key = if required.contains(&name.as_str()) {
                name.clone()
            } else {
                format!("{name}?")
            };
            (key, Value::from(type_of(property)))
        })
        .collect()
}

/// A property's type in a word: its `type` (several joined with `|`), its `enum` values, the
/// types of its `anyOf`/`oneOf`, `object` for a reference, `any` without.
fn type_of(property: &Value) -> String {
    if let Some(values) = property.get("enum").and_then(Value::as_array) {
        return values
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("|");
    }
    match property.get("type") {
        Some(Value::String(kind)) => return array_of(kind, property),
        Some(Value::Array(kinds)) => {
            return kinds
                .iter()
                .filter_map(Value::as_str)
                .map(|kind| array_of(kind, property))
                .collect::<Vec<_>>()
                .join("|");
        }
        _ => {}
    }
    let alternatives = property
        .get("anyOf")
        .or_else(|| property.get("oneOf"))
        .and_then(Value::as_array);
    if let Some(alternatives) = alternatives {
        let mut kinds: Vec<String> = Vec::new();
        for kind in alternatives.iter().map(type_of) {
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        return kinds.join("|");
    }
    if property.get("$ref").is_some() {
        return "object".to_owned();
    }
    "any".to_owned()
}

/// `kind`, an array as `<item type>[]`.
fn array_of(kind: &str, property: &Value) -> String {
    match (kind, property.get("items")) {
        ("array", Some(items)) => format!("{}[]", type_of(items)),
        _ => kind.to_owned(),
    }
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
