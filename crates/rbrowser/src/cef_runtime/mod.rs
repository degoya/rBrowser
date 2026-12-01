//! A person's own CEF runtime (RB-100-11): instead of the bundled CEF, rBrowser runs a build the
//! person made of exactly the pinned version (for example with H.264 and AAC), after they
//! confirmed its folder and the SHA-256 of its library - bound to the manifest of every file the
//! copy takes. rBrowser ships, hosts and downloads no such build.
//!
//! The setting `engines.chromium.ownRuntime` is the person's alone: user scope, `x-protected`
//! (never MCP), never a project's. Before CEF loads, the start checks the folder
//! ([`check`], per platform [`layout`], on macOS the framework's architecture, [`macho`], on Unix
//! who may write it, [`perms`]), the confirmation ([`confirm`]), brings the copy up to date - made
//! whole in a staging folder, verified against the confirmed manifest, renamed into place
//! ([`copy`], [`copy_bundle`], [`sync`]) - and starts it in its stead ([`start`], [`decide`]); the
//! copy finds the installation's files through its marker, never starts another, and sends a
//! direct start back to the installation when it is no longer current ([`in_copy`]). Anything amiss runs the bundled runtime, and a notice names
//! the reason and the expected version ([`status`]). The settings window shows the state and
//! takes the person's confirmation ([`view`]).
//!
//! | Part | Module |
//! | --- | --- |
//! | Shared, pure and tested everywhere | [`layout`], [`check`], [`perms`], [`macho`], [`confirm`], [`copy`], [`copy_bundle`], [`sync`], [`decide`], [`in_copy`], [`status`], [`start`], [`view`] |
//! | Per platform, behind one seam (`platform`, `sync`, `relaunch`, `hold`, `REPLACES_PROCESS`) | `os_windows.rs`, `os_macos.rs`, `os_linux.rs`, `os_other.rs` |

pub mod check;
pub mod confirm;
pub mod copy;
pub mod copy_bundle;
pub mod decide;
pub mod in_copy;
pub mod layout;
pub mod macho;
pub mod perms;
pub mod start;
pub mod status;
pub mod sync;
#[cfg(test)]
mod test_support;
pub mod view;

// The platform's part: one module per OS, each giving `platform`, `sync`, `relaunch`, `hold`
// and `REPLACES_PROCESS`.
#[cfg(windows)]
#[path = "os_windows.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "os_macos.rs"]
mod os;
#[cfg(target_os = "linux")]
#[path = "os_linux.rs"]
mod os;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
#[path = "os_other.rs"]
mod os;

/// The settings key: the folder of the person's CEF distribution; empty runs the bundled runtime.
pub const SETTING_KEY: &str = "engines.chromium.ownRuntime";
/// The CEF version this rBrowser is built for, the full `CEF_VERSION` of the pin
/// (`158.0.6+g23f1736+chromium-158.0.8127.89`, `build.rs` from `scripts/lib/tool-versions.sh`).
pub const EXPECTED_VERSION: &str = env!("RB_CEF_BUILD_VERSION");
/// The folder of the copies and the confirmation in the local folder.
pub const RUNTIME_DIR: &str = "cef-runtime";
