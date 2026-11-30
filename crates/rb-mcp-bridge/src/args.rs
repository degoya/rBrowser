//! The command line of `rbrowser-mcp`: `[mcp] [--project DIR]`, `--help`, `--version`. The
//! leading `mcp` is what every client entry of the MCP setup carries (`"args": ["mcp"]`), so an
//! entry for the bridge differs from one for `rbrowser.exe mcp` in its command alone.

use std::ffi::OsString;

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invocation {
    /// Forward stdio, for the project given (else the one found from the working folder).
    Bridge {
        /// `--project DIR` as written.
        project: Option<OsString>,
    },
    /// Print [`USAGE`].
    Help,
    /// Print the version.
    Version,
}

/// The text of `--help`.
pub const USAGE: &str = "\
rbrowser-mcp: rBrowser's MCP bridge for AI clients. It speaks MCP on stdin and stdout and
forwards to the running rBrowser of the project, found upwards from the working folder.

Usage: rbrowser-mcp [mcp] [--project DIR]

Options:
  --project DIR  the project folder (a Linux path from WSL is taken too)
  -h, --help     this text
  -V, --version  the version

Exit codes:
  0  the client closed stdin
  1  stdin or stdout failed
  2  wrong command line, or several rBrowser windows run and no project was given
  3  no rBrowser was reached while the client was connected
  4  the project folder does not exist
";

/// Reads `args` (without the program).
///
/// # Errors
///
/// What is wrong, for stderr: an unknown argument by its name, `--project` without a folder or
/// twice.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Invocation, String> {
    let mut project = None;
    let mut rest = args.into_iter().peekable();
    if rest.peek().is_some_and(|first| first == "mcp") {
        rest.next();
    }
    while let Some(arg) = rest.next() {
        let text = arg.to_string_lossy();
        let given = match &*text {
            "-h" | "--help" => return Ok(Invocation::Help),
            "-V" | "--version" => return Ok(Invocation::Version),
            "--project" => rest
                .next()
                .ok_or_else(|| "--project needs a folder".to_owned())?,
            "tools" => {
                return Err(
                    "the bridge only forwards; `rbrowser mcp tools` prints the tool definitions"
                        .to_owned(),
                );
            }
            other => match other.strip_prefix("--project=") {
                Some(dir) if !dir.is_empty() => OsString::from(dir),
                _ => return Err(format!("unknown argument `{other}` (see --help)")),
            },
        };
        if project.replace(given).is_some() {
            return Err("more than one project folder given".to_owned());
        }
    }
    Ok(Invocation::Bridge { project })
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
