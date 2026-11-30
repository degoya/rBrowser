//! What a process of the program folder is, read from its image and its command line
//! (RB-099-32): the browser process, one of CEF's children (`--type=renderer`, `gpu-process`,
//! `utility`, `crashpad-handler`), the sidecar (`node sidecar/dist/main.js`), the MCP bridge
//! (`rbrowser mcp`, which an MCP client such as Claude Code keeps running for its whole
//! session), the console twin `rbrowser.com` or the updater. The diagnostics list them, the
//! updater names what still holds the folder, and the app's end lets go of its own CEF children
//! ([`crate::own`]). Pure: no process is read here.

/// What a process is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProcessRole {
    /// rBrowser's browser process: the window.
    Browser,
    /// A CEF renderer.
    Renderer,
    /// CEF's GPU process.
    Gpu,
    /// A CEF utility process (the network or the storage service, ...).
    Utility,
    /// CEF's crash handler.
    Crashpad,
    /// Another CEF child.
    OtherChild,
    /// The Node sidecar (WebKit, flows, Lighthouse).
    Sidecar,
    /// `rbrowser mcp` or `rbrowser-mcp` (RB-099-40), the stdio bridge an MCP client runs.
    McpBridge,
    /// `rbrowser.com`, the console twin, for anything but `mcp`.
    ConsoleTwin,
    /// `rbrowser-updater`.
    Updater,
    /// Anything else.
    Other,
}

impl ProcessRole {
    /// A stable id, for the diagnostics.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Renderer => "renderer",
            Self::Gpu => "gpu",
            Self::Utility => "utility",
            Self::Crashpad => "crashpad",
            Self::OtherChild => "cef-child",
            Self::Sidecar => "sidecar",
            Self::McpBridge => "mcp-bridge",
            Self::ConsoleTwin => "console-twin",
            Self::Updater => "updater",
            Self::Other => "other",
        }
    }

    /// What a person reads in a log or an update failure (English, like every log line).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Browser => "rBrowser window",
            Self::Renderer => "CEF renderer",
            Self::Gpu => "CEF GPU process",
            Self::Utility => "CEF utility process",
            Self::Crashpad => "CEF crash handler",
            Self::OtherChild => "CEF child process",
            Self::Sidecar => "Node sidecar",
            Self::McpBridge => "MCP bridge (an MCP client such as Claude Code keeps it running)",
            Self::ConsoleTwin => "rbrowser.com console",
            Self::Updater => "rBrowser updater",
            Self::Other => "other program",
        }
    }

    /// Whether CEF started it for a browser process: it has no reason to outlive that process.
    #[must_use]
    pub fn is_cef_child(self) -> bool {
        matches!(
            self,
            Self::Renderer | Self::Gpu | Self::Utility | Self::Crashpad | Self::OtherChild
        )
    }
}

/// The role of a process whose image is `image` (a full path or a file name, with `\` or `/`)
/// and whose command line is `command_line` (Windows' one string; the program first).
#[must_use]
pub fn role_of(image: &str, command_line: &str) -> ProcessRole {
    let name = file_stem(image);
    let args = split_command_line(command_line);
    let args = args.get(1..).unwrap_or_default();
    if name == "rbrowser-updater" {
        return ProcessRole::Updater;
    }
    // The bridge without CEF (RB-099-40), whatever its arguments.
    if name == "rbrowser-mcp" {
        return ProcessRole::McpBridge;
    }
    if name == "node" {
        let sidecar = args.iter().any(|arg| {
            arg.replace('\\', "/")
                .to_ascii_lowercase()
                .ends_with("sidecar/dist/main.js")
        });
        return if sidecar {
            ProcessRole::Sidecar
        } else {
            ProcessRole::Other
        };
    }
    if !name.starts_with("rbrowser") {
        return ProcessRole::Other;
    }
    if let Some(kind) = args.iter().find_map(|arg| arg.strip_prefix("--type=")) {
        return match kind {
            "renderer" => ProcessRole::Renderer,
            "gpu-process" => ProcessRole::Gpu,
            "utility" => ProcessRole::Utility,
            "crashpad-handler" => ProcessRole::Crashpad,
            _ => ProcessRole::OtherChild,
        };
    }
    let bridge = args
        .iter()
        .enumerate()
        .any(|(at, arg)| arg == "mcp" && (at == 0 || args[at - 1] != "--project"));
    if bridge {
        ProcessRole::McpBridge
    } else if extension(image) == "com" {
        ProcessRole::ConsoleTwin
    } else {
        ProcessRole::Browser
    }
}

/// The arguments of a Windows command line: whitespace separates them, a double quote opens and
/// closes a stretch in which it does not, and the quotes themselves are dropped. Enough to read
/// the switches a role is told by; backslash escapes before a quote are not undone.
#[must_use]
pub fn split_command_line(command_line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in command_line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(current);
    }
    args
}

/// The file name of `image`, after either separator.
fn file_name(image: &str) -> &str {
    image.rsplit(['\\', '/']).next().unwrap_or(image)
}

/// The file name of `image` without its extension, lower case.
fn file_stem(image: &str) -> String {
    let name = file_name(image);
    let stem = match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    };
    stem.to_ascii_lowercase()
}

/// The extension of `image`, lower case; empty without one.
fn extension(image: &str) -> String {
    file_name(image)
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "role_tests.rs"]
mod tests;
