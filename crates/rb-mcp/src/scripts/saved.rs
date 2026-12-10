//! Saved scripts as MCP tools (RB-110-21): a file `<mcp.scripts.dir>/<name>.js` of the project
//! (`.rbrowser/scripts/` by default, checked in like the breakpoints) is offered as the tool
//! `script_<name>`, run exactly as `script_run` runs a script - same sandbox, limits, guards and
//! codes - with the tool's arguments as `args` and its `target` as `target`.
//!
//! A file begins with its head, a block comment holding one JSON object:
//!
//! ```js
//! /* {
//!   "description": "Navigates every view to url and answers the views with overflow.",
//!   "params": { "type": "object", "properties": { "url": { "type": "string" } },
//!               "required": ["url"] },
//!   "readOnly": true
//! } */
//! await rb.navigate({ target, url: args.url });
//! ```
//!
//! `description` and `params` (the JSON schema of the arguments, an object schema without a
//! property `target`, which every saved tool takes) are required, `readOnly` (a hint for the
//! client) is optional. A saved script is project content, so foreign code: it is offered only
//! with `mcp.scripts.enabled` in a workspace a person trusted, and the app reads it again and
//! checks the trust again at every call ([`crate::Backend::saved_script`]). A name that is not
//! `[a-z0-9_]{1,48}` is not a saved script; one whose name or `script_<name>` is a tool already
//! is not offered ([`conflict`]). Which files the folder holds and how they parse is the app's
//! catalogue ([`SavedScripts`]); this module holds the rules and the tool.

use rmcp::model::{Tool, ToolAnnotations};
use serde_json::{Map, Value};

use super::MAX_CODE_BYTES;

/// The prefix of a saved script's tool.
pub const PREFIX: &str = "script_";
/// The extension of a saved script's file.
pub const EXTENSION: &str = "js";
/// The folder of the saved scripts when `mcp.scripts.dir` is not set; the folder is
/// `.rbrowser/scripts` or one inside it, which workspace trust covers.
pub const DEFAULT_DIR: &str = ".rbrowser/scripts";
/// The setting of the folder.
pub const DIR_KEY: &str = "mcp.scripts.dir";
/// The longest name.
pub const MAX_NAME: usize = 48;
/// The most saved scripts read from the folder.
pub const MAX_SCRIPTS: usize = 100;
/// The longest description.
pub const MAX_DESCRIPTION: usize = 1024;
/// The most bytes of `params` as JSON.
pub const MAX_SCHEMA_BYTES: usize = 16 * 1024;
/// The code of a saved script in a workspace nobody trusted.
pub const UNTRUSTED: &str = "scripts.untrusted";
/// The code of a saved script that is not there (any more).
pub const NOT_FOUND: &str = "scripts.not_found";
/// The code of a saved script whose file is no valid saved script now.
pub const INVALID: &str = "scripts.invalid";
/// The code of an `mcp.scripts.dir` outside `.rbrowser/scripts`, or one reached through a link.
pub const BAD_DIR: &str = "scripts.bad_dir";

/// A saved script's head.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    /// What the tool does, as `tools/list` says it.
    pub description: String,
    /// The JSON schema of the arguments (an object schema).
    pub params: Value,
    /// The script only reads (`readOnlyHint`).
    pub read_only: bool,
}

/// A saved script to run: its name, head and whole source (the head comment included, so a
/// failure's line is the file's).
#[derive(Clone, Debug, PartialEq)]
pub struct SavedScript {
    /// The file name without `.js`.
    pub name: String,
    /// Its head.
    pub head: Head,
    /// The file's text.
    pub code: String,
}

/// One file of the folder as the catalogue read it.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedEntry {
    /// The file name without `.js`.
    pub name: String,
    /// Relative to the project root, with `/`.
    pub path: String,
    /// Its head, or why the file is not offered (head, syntax, size).
    pub head: Result<Head, String>,
}

/// The saved scripts of the project as the app's catalogue found them, with what decides
/// whether any is offered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedScripts {
    /// `mcp.scripts.enabled`.
    pub enabled: bool,
    /// The workspace is trusted.
    pub trusted: bool,
    /// Every file with a valid name, by name.
    pub entries: Vec<SavedEntry>,
}

/// Whether a saved script is offered, and why not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Listed as `script_<name>`.
    Offered,
    /// `mcp.scripts.enabled` is off.
    Disabled,
    /// The workspace is not trusted.
    Untrusted,
    /// The file is not a valid saved script; the reason.
    Invalid(String),
    /// Its name or `script_<name>` is this tool's already.
    Conflict(String),
}

impl SavedScripts {
    /// Whether `entry` is offered; `taken` says whether a core or plugin tool has a name.
    pub fn status(&self, entry: &SavedEntry, taken: impl Fn(&str) -> bool) -> Status {
        match &entry.head {
            Err(reason) => Status::Invalid(reason.clone()),
            Ok(_) => {
                if let Some(tool) = conflict(&entry.name, taken) {
                    Status::Conflict(tool)
                } else if !self.trusted {
                    Status::Untrusted
                } else if !self.enabled {
                    Status::Disabled
                } else {
                    Status::Offered
                }
            }
        }
    }

    /// The entries offered, with their heads.
    pub fn offered(&self, taken: impl Fn(&str) -> bool) -> Vec<(&SavedEntry, &Head)> {
        self.entries
            .iter()
            .filter(|entry| self.status(entry, &taken) == Status::Offered)
            .filter_map(|entry| entry.head.as_ref().ok().map(|head| (entry, head)))
            .collect()
    }
}

/// Whether `name` is a saved script's name: `[a-z0-9_]`, 1 to [`MAX_NAME`] characters.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// The tool of the saved script `name`.
#[must_use]
pub fn tool_name(name: &str) -> String {
    format!("{PREFIX}{name}")
}

/// The saved script's name of the tool `tool`, when it has the form of one.
#[must_use]
pub fn name_of_tool(tool: &str) -> Option<&str> {
    tool.strip_prefix(PREFIX).filter(|name| valid_name(name))
}

/// The tool a saved script `name` would shadow: `script_<name>` or `name` itself, so a model
/// never mistakes `script_navigate` for `navigate`.
pub fn conflict(name: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    let prefixed = tool_name(name);
    if taken(&prefixed) {
        Some(prefixed)
    } else if taken(name) {
        Some(name.to_owned())
    } else {
        None
    }
}

/// The head of `source`.
///
/// # Errors
///
/// Why the file is no saved script, in English: too long, no head comment, the head not JSON,
/// a field missing, of the wrong type, too long, or unknown.
pub fn parse(source: &str) -> Result<Head, String> {
    if source.len() > MAX_CODE_BYTES {
        return Err(format!("the file is longer than {MAX_CODE_BYTES} bytes"));
    }
    let text = source.trim_start_matches('\u{feff}').trim_start();
    let Some(rest) = text.strip_prefix("/*") else {
        return Err(
            "the file does not begin with its head, a block comment /* { \"description\", \
             \"params\" } */"
                .to_owned(),
        );
    };
    let Some((comment, _)) = rest.split_once("*/") else {
        return Err("the head comment is not closed with */".to_owned());
    };
    let fields = match serde_json::from_str::<Value>(comment.trim()) {
        Ok(Value::Object(fields)) => fields,
        Ok(_) => return Err("the head is not a JSON object".to_owned()),
        Err(error) => return Err(format!("the head is not JSON: {error}")),
    };
    head_of(fields)
}

fn head_of(mut fields: Map<String, Value>) -> Result<Head, String> {
    let description = match fields.remove("description") {
        Some(Value::String(text)) if !text.trim().is_empty() => text.trim().to_owned(),
        _ => return Err("the head has no description (a non-empty string)".to_owned()),
    };
    if description.chars().count() > MAX_DESCRIPTION {
        return Err(format!(
            "the description is longer than {MAX_DESCRIPTION} characters"
        ));
    }
    let params = fields
        .remove("params")
        .ok_or_else(|| "the head has no params (the JSON schema of the arguments)".to_owned())?;
    check_params(&params)?;
    let read_only = match fields.remove("readOnly") {
        None => false,
        Some(Value::Bool(read_only)) => read_only,
        Some(_) => return Err("readOnly is true or false".to_owned()),
    };
    if let Some(unknown) = fields.keys().next() {
        return Err(format!(
            "the head has the unknown field {unknown}; it takes description, params and readOnly"
        ));
    }
    Ok(Head {
        description,
        params,
        read_only,
    })
}

fn check_params(params: &Value) -> Result<(), String> {
    let is_object_schema = params
        .as_object()
        .is_some_and(|schema| schema.get("type") == Some(&Value::from("object")));
    if !is_object_schema {
        return Err("params is a JSON schema of type object".to_owned());
    }
    if params.to_string().len() > MAX_SCHEMA_BYTES {
        return Err(format!(
            "params is longer than {MAX_SCHEMA_BYTES} bytes as JSON"
        ));
    }
    if params
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|properties| properties.contains_key("target"))
    {
        return Err(
            "params has a property target; every saved script takes target already".to_owned(),
        );
    }
    Ok(())
}

/// Checks `args` against what `params` says of them plainly: every `required` argument is there
/// and, with `additionalProperties: false`, no other. The script checks the rest itself.
///
/// # Errors
///
/// The argument missing or not taken.
pub fn check_args(params: &Value, args: &Map<String, Value>) -> Result<(), String> {
    let required = params
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str);
    for name in required {
        if !args.contains_key(name) {
            return Err(format!("the argument {name} is required"));
        }
    }
    if params.get("additionalProperties") == Some(&Value::Bool(false)) {
        let known = params.get("properties").and_then(Value::as_object);
        if let Some(unknown) = args
            .keys()
            .find(|name| !known.is_some_and(|known| known.contains_key(*name)))
        {
            return Err(format!("the argument {unknown} is not taken"));
        }
    }
    Ok(())
}

/// The description of a saved tool's `target`.
const TARGET_DESCRIPTION: &str =
    "\"all\" (default), a view id or a breakpoint id; the script gets it as target";

/// The tool of `entry`: its description with its file, its `params` with `target`, and its
/// hints - a read when its head says so, else as `script_run`.
#[must_use]
pub fn tool(entry: &SavedEntry, head: &Head) -> Tool {
    let description = format!(
        "{} (Saved script {}, run in MCP code mode's sandbox with the guards of a direct call.)",
        head.description, entry.path
    );
    let mut schema = crate::tools::plugins::with_target(&head.params);
    if let Some(Value::Object(target)) = schema
        .get_mut("properties")
        .and_then(|properties| properties.get_mut("target"))
    {
        target.insert("description".to_owned(), Value::from(TARGET_DESCRIPTION));
    }
    let annotations = if head.read_only {
        ToolAnnotations::from_raw(None, Some(true), None, None, Some(true))
    } else {
        ToolAnnotations::from_raw(None, None, Some(true), None, Some(true))
    };
    Tool::new(tool_name(&entry.name), description, schema).with_annotations(annotations)
}

#[cfg(test)]
#[path = "saved_tests.rs"]
mod tests;
