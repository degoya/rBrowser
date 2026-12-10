//! `rbrowser-mcp`: rBrowser's stdio MCP bridge without CEF and without `rbrowser.dll`
//! (RB-099-40).
//!
//! `rbrowser.exe mcp` is CEF's sandbox bootstrap: it loads `rbrowser.dll`, `libcef.dll` and
//! `chrome_elf.dll` and holds them for an MCP client's whole session, so the program folder
//! cannot be replaced while a client is connected. This program does the same forward
//! (`rb_mcp::stdio`, RB-030-02) with nothing of the browser in it, and on Windows it runs from a
//! copy in the local folder that the app keeps up to date ([`install`], [`layout`]):
//!
//! - [`args`]: `rbrowser-mcp [mcp] [--project DIR]` - the `mcp` the client entries carry is
//!   taken, so an entry differs from one for `rbrowser.exe mcp` in its command alone.
//! - [`paths`]: the command line's folders (shared with `rbrowser`'s CLI); a drive path under
//!   the caller's automount root ([`automount`], the distribution's `wsl.conf`).
//! - [`project`]: the project as `rbrowser mcp` finds it - given (a Linux path from WSL
//!   translated to the share), else upwards from the working folder; never the last project.
//! - [`autostart`]: `mcp.stdioAutoStart`, shared with `rbrowser mcp`.
//! - [`run`]: finds the instance file, forwards stdin and stdout, ends with its client.
//!
//! The token is read from the instance file and goes into the `Authorization` header only: the
//! bridge writes no log, and no message or exit names it.

pub mod args;
pub mod automount;
pub mod autostart;
pub mod install;
pub mod layout;
pub mod paths;
pub mod project;
pub mod run;

pub use run::main_code;
