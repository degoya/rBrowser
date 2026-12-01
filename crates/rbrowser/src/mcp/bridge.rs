//! `rbrowser-mcp` on the app's side (RB-099-40): the bridge without CEF that the MCP setup and
//! `mcp.copy_config` register instead of `rbrowser.exe mcp`, which holds the program folder for
//! a client's whole session (`rbrowser.dll`, `libcef.dll`, `chrome_elf.dll`).
//!
//! On Windows the app copies the bridge the package ships beside it to
//! `<local>/mcp-bridge/rbrowser-mcp.exe` at every start, on a thread of its own
//! ([`on_start`], `rb_mcp_bridge::install`), and the setup registers that copy. Elsewhere a
//! running program's file is never locked, and the bridge beside the program is registered. A
//! build without the bridge registers the program itself, as before; an entry on
//! `rbrowser.exe mcp` keeps working either way.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rb_mcp_bridge::install::{self, Copied, Swept};
use rb_mcp_bridge::layout::{self, Manifest};

/// The program an MCP client starts for rBrowser when `exe` runs with the local folder `local`
/// on Windows (`windows`) or elsewhere: the bridge's copy (Windows) or the bridge beside the
/// program when `exists` finds it, else `exe` itself (`rbrowser mcp`).
#[must_use]
pub fn command_exe(
    exe: &Path,
    local: Option<&Path>,
    windows: bool,
    exists: &dyn Fn(&Path) -> bool,
) -> PathBuf {
    let bridge = if windows {
        local.map(|local| layout::copy_path(local, true))
    } else {
        exe.parent()
            .map(|folder| folder.join(layout::bridge_file_name(false)))
    };
    bridge
        .filter(|path| exists(path))
        .unwrap_or_else(|| exe.to_path_buf())
}

/// [`command_exe`] for this program.
#[must_use]
pub fn command_here() -> PathBuf {
    let exe = rb_util::program::executable().unwrap_or_default();
    command_exe(
        &exe,
        rb_config::local_dir().as_deref(),
        cfg!(windows),
        &Path::is_file,
    )
}

/// The core is up: on Windows the bridge's copy is brought up to date, its manifest written and
/// the copies replaced earlier removed, off the UI thread. Elsewhere nothing is copied.
pub fn on_start() {
    if !cfg!(windows) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("mcp-bridge".to_owned())
        .spawn(install_here);
    if let Err(error) = spawned {
        tracing::warn!(%error, "the MCP bridge's copy was not brought up to date");
    }
}

fn install_here() {
    let (Ok(exe), Some(local)) = (rb_util::program::executable(), rb_config::local_dir()) else {
        return;
    };
    let Some(folder) = exe.parent() else {
        return;
    };
    let shipped = folder.join(layout::bridge_file_name(true));
    match install::install(&shipped, &local, &stamp()) {
        Ok(Copied::NotShipped) => {
            tracing::info!("no rbrowser-mcp beside the program: MCP clients use rbrowser mcp");
            return;
        }
        Ok(copied) => {
            tracing::info!(?copied, copy = %layout::copy_path(&local, true).display(), "the MCP bridge's copy");
        }
        // An older copy still forwards; the next start tries again.
        Err(error) => tracing::warn!(%error, "the MCP bridge could not be copied"),
    }
    let manifest = Manifest::new(&exe, rb_config::user_settings_path().as_deref());
    if let Err(error) = install::write_manifest(&local, &manifest) {
        tracing::warn!(%error, "the MCP bridge's manifest could not be written");
    }
    let swept = install::sweep(&local);
    if swept != Swept::default() {
        tracing::info!(
            removed = swept.removed,
            still_running = swept.kept,
            "the MCP bridge's replaced copies"
        );
    }
}

/// A name part no other start of this or another process uses: the time and the process id.
fn stamp() -> String {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    format!(
        "{}-{}-{}",
        now.as_secs(),
        now.subsec_nanos(),
        std::process::id()
    )
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;
