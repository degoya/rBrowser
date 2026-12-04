//! What `app.setup_wizard` is asked for, and the pages window's route it opens (RB-091-05,
//! RB-100-21). `{ "step": "project" }` opens the project step; with `"folder": "<absolute path>"`
//! too, the step opens with that folder chosen (`#/setup/project?folder=<percent-encoded>`), as
//! if the person had picked it in the step's folder dialog: only preselected, the config is
//! still written by the person's "Write config & continue" alone, and never over one.

use std::path::Path;

use rb_commands::CommandError;
use serde_json::{Map, Value};

use super::{PROJECT_STEP, ROUTE};

/// The route's query parameter that carries the folder (`ui/src/firstrun/steps.ts`,
/// `folderOfHash`).
pub const FOLDER_PARAM: &str = "folder";

/// The command's arguments, checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenArgs {
    /// The step to open at; a value that is no string opens the start, as it always did.
    pub step: Option<String>,
    /// An existing folder, absolute: the project step opens with it chosen.
    pub folder: Option<String>,
}

/// Checks `args`: nothing, or an object of `step` and `folder`; `folder` is an absolute path of
/// an existing folder and goes with `step: "project"`.
///
/// # Errors
///
/// [`CommandError::InvalidArgs`] with a short reason for anything else.
pub fn parse(args: &Value) -> Result<OpenArgs, CommandError> {
    let invalid = |why: &str| CommandError::InvalidArgs(why.to_owned());
    let empty = Map::new();
    let args = match args {
        Value::Null => &empty,
        Value::Object(args) => args,
        _ => return Err(invalid("expected an object")),
    };
    if let Some(name) = args
        .keys()
        .find(|name| !matches!(name.as_str(), "step" | "folder"))
    {
        return Err(invalid(&format!("unknown argument `{name}`")));
    }
    let step = args.get("step").and_then(Value::as_str).map(str::to_owned);
    let Some(folder) = args.get(FOLDER_PARAM) else {
        return Ok(OpenArgs { step, folder: None });
    };
    let folder = folder
        .as_str()
        .ok_or_else(|| invalid("`folder` is a string"))?;
    if folder.chars().any(char::is_control) {
        return Err(invalid("`folder` has a control character"));
    }
    let path = Path::new(folder);
    if !path.is_absolute() {
        return Err(invalid("`folder` is an absolute path"));
    }
    if !path.is_dir() {
        return Err(invalid("`folder` is no existing folder"));
    }
    if step.as_deref() != Some(PROJECT_STEP) {
        return Err(invalid("`folder` goes with `step: project`"));
    }
    Ok(OpenArgs {
        step,
        folder: Some(folder.to_owned()),
    })
}

/// The route of `step`: the project step's key - with `folder` chosen, percent-encoded, when
/// given - else the wizard's start.
#[must_use]
pub fn route(step: Option<&str>, folder: Option<&str>) -> String {
    match (step, folder) {
        (Some(PROJECT_STEP), Some(folder)) => format!(
            "{ROUTE}/{PROJECT_STEP}?{FOLDER_PARAM}={}",
            percent_encode(folder)
        ),
        (Some(PROJECT_STEP), None) => format!("{ROUTE}/{PROJECT_STEP}"),
        _ => ROUTE.to_owned(),
    }
}

/// `text` with every byte but the unreserved ones (`A-Z a-z 0-9 - . _ ~`) as `%XX`, so neither
/// `#`, `?`, `&` nor `+` changes what the page reads (`URLSearchParams` decodes it).
fn percent_encode(text: &str) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(char::from(DIGITS[usize::from(byte >> 4)]));
            out.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
        }
    }
    out
}

#[cfg(test)]
#[path = "open_args_tests.rs"]
mod tests;
