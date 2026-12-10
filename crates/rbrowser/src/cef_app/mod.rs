//! The CEF application (Windows; the macOS test build, RB-090-15; Linux, RB-097-05): the entry
//! points, the launch before CEF starts, and the window and views (ADR 0001). Two entries share
//! [`run`] on Windows: `RunWinMain`, which CEF's `bootstrap.exe` (shipped as `rbrowser.exe`)
//! calls in `rbrowser.dll` with the sandbox, and [`run_plain`] for `rbrowser-nosandbox.exe`. On
//! macOS [`run_plain`] is the bundle's `rbrowser` and [`run_helper`] its helper apps'
//! executable. On Linux [`run_plain`] is `rbrowser` itself, every CEF subprocess included, with
//! the sandbox of the kernel's user namespaces or the setuid `chrome-sandbox`
//! (`crate::sandbox_linux`).
//!
//! The Win32 modules have a macOS twin of the same name under `macos/` (the `path` attributes
//! below): what macOS does not have yet is a no-op there that says so, so the grid, the views
//! and the shell run on both. Linux takes the same twins where they hold for both - the POSIX
//! CDP pipe and the no-ops - and one of its own under `linux/` where macOS calls AppKit.

#[cfg_attr(
    any(target_os = "macos", target_os = "linux"),
    path = "macos/activate.rs"
)]
mod activate;
mod active_label;
mod address_field;
mod app;
// Basic auth per environment (RB-094-08).
#[cfg(target_os = "macos")]
#[path = "macos/application.rs"]
mod application;
mod auth;
mod backend;
#[cfg_attr(
    any(target_os = "macos", target_os = "linux"),
    path = "macos/board_pan.rs"
)]
mod board_pan;
mod canvas_board;
mod cef_log;
mod cell_footers;
mod cell_info;
mod cell_labels;
mod console;
mod context_menu;
mod core_workers;
mod devtools;
mod dialogs;
mod embed;
#[cfg_attr(
    any(target_os = "macos", target_os = "linux"),
    path = "macos/embed_windows.rs"
)]
mod embed_windows;
mod engine_badge;
mod external_screen;
mod frame;
mod gallery_window;
mod grid;
mod handle;
mod icon;
// What AppKit does with a click in the main window, in the log (macOS; RB-100-20).
mod input_diag;
mod keys;
mod label_strip;
mod leftovers;
// The Linux entry and its sandbox check (RB-097-05).
#[cfg(target_os = "linux")]
#[path = "linux/entry.rs"]
mod linux;
#[cfg_attr(target_os = "macos", path = "macos/message_box.rs")]
#[cfg_attr(target_os = "linux", path = "linux/message_box.rs")]
mod message_box;
mod native_menu;
mod page_windows;
mod page_zoom;
mod panel_dock;
#[cfg_attr(any(target_os = "macos", target_os = "linux"), path = "macos/pipe.rs")]
mod pipe;
mod placed;
mod pop_out;
mod popup;
mod process;
mod queries;
mod render;
mod render_views;
mod report_scheme;
mod report_window;
mod scheme;
mod settings_window;
mod sitemap_scheme;
mod splitter;
mod start;
mod status_bar;
#[cfg_attr(
    any(target_os = "macos", target_os = "linux"),
    path = "macos/strip_clicks.rs"
)]
mod strip_clicks;
mod take_focus;
mod task;
mod teardown;
mod theme;
#[cfg_attr(target_os = "macos", path = "macos/theme_dwm.rs")]
#[cfg_attr(target_os = "linux", path = "linux/theme_dwm.rs")]
mod theme_dwm;
mod ui_watchdog;
mod video_scheme;
mod view_focus;
mod view_menus;
mod views;
mod window;
mod zoom;
mod zoom_menu;

use std::path::{Path, PathBuf};

use cef::*;

use crate::cli::{Cli, Plan};
use crate::control::CoreSetup;
use crate::host::state::default_config;
use crate::{launch, project, shell};
use app::{RbApp, SWITCHES};
use process::run;
use start::{LAUNCH, Launch};

/// The exit code when the app is started from the WSL share.
const EXIT_WSL_SHARE: i32 = 2;

#[cfg(target_os = "linux")]
pub use linux::run_plain;

/// Entry of the plain executable (no sandbox).
#[cfg(windows)]
pub fn run_plain() -> i32 {
    // Must be the very first CEF call, or libcef aborts with exit code 3 (ADR 0001, Decision 1).
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = args::Args::new();
    let Some(command_line) = args.as_cmd_line() else {
        return 1;
    };
    run(
        args.as_main_args(),
        &command_line,
        std::ptr::null_mut(),
        false,
    )
}

/// Entry of the macOS app, `rBrowser.app/Contents/MacOS/rbrowser` (RB-090-15). The CEF
/// framework is loaded from the bundle first - every CEF call before it would fail -, then the
/// CDP pipe takes its descriptors before anything else opens a file, and the shared
/// application becomes one Chromium's message pump can drive. No sandbox in the test build.
#[cfg(target_os = "macos")]
pub fn run_plain() -> i32 {
    // Before the framework loads: a confirmed own CEF runtime runs from its copy (RB-100-11).
    if let Some(code) = crate::cef_runtime::start::before_framework() {
        return code;
    }
    let Some(loader) = load_framework(false) else {
        return 1;
    };
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    pipe::reserve();
    let Some(main_thread) = objc2::MainThreadMarker::new() else {
        eprintln!("rbrowser: the app must start on the main thread");
        return 1;
    };
    application::install(main_thread);
    let args = args::Args::new();
    let Some(command_line) = args.as_cmd_line() else {
        return 1;
    };
    let code = run(
        args.as_main_args(),
        &command_line,
        std::ptr::null_mut(),
        false,
    );
    drop(loader);
    code
}

/// Entry of the helper apps of the macOS bundle (RB-090-15): the framework three folders up,
/// then the subprocess CEF started the helper for, with the app's own application object.
#[cfg(target_os = "macos")]
pub fn run_helper() -> i32 {
    let Some(_loader) = load_framework(true) else {
        return 1;
    };
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = args::Args::new();
    let mut app = RbApp::new();
    execute_process(
        Some(args.as_main_args()),
        Some(&mut app),
        std::ptr::null_mut(),
    )
}

/// Loads the CEF framework of the bundle the running executable belongs to (`helper`: from a
/// helper app). `None`, said on stderr, when the executable lies in no bundle.
#[cfg(target_os = "macos")]
fn load_framework(helper: bool) -> Option<library_loader::LibraryLoader> {
    let exe = std::env::current_exe().ok()?;
    // The loader panics on a missing framework: checked here first.
    if !crate::bundle::framework(&exe, helper).is_some_and(|path| path.exists()) {
        eprintln!(
            "rbrowser: no CEF framework beside {}; start rBrowser.app, not the bare executable",
            exe.display()
        );
        return None;
    }
    let loader = library_loader::LibraryLoader::new(&exe, helper);
    if !loader.load() {
        eprintln!("rbrowser: the CEF framework could not be loaded");
        return None;
    }
    Some(loader)
}

/// Entry of the sandboxed layout: CEF's `bootstrap.exe`, renamed `rbrowser.exe`, loads
/// `rbrowser.dll` and calls this with the sandbox information.
///
/// # Safety
///
/// Called by `bootstrap.exe` only, with the arguments of its `wWinMain` and a valid
/// `sandbox_info` from the CEF sandbox.
#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "the exported entry point bootstrap.exe calls by name"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn RunWinMain(
    instance: sys::HINSTANCE,
    _command_line: *const u8,
    _command_show: i32,
    sandbox_info: *mut u8,
) -> i32 {
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = args::Args::from(MainArgs { instance });
    let Some(command_line) = args.as_cmd_line() else {
        return 1;
    };
    run(args.as_main_args(), &command_line, sandbox_info, true)
}

/// CEF did not start: the reason (its exit code) in the log and in a message box, so a start
/// without a window never ends silently (an elevated start, a profile still in use).
fn start_failed(profile: &Path) -> i32 {
    let failure = crate::start_failure::StartFailure::new(get_exit_code());
    let logs = LAUNCH
        .get()
        .and_then(|launch| launch.setup.diag.as_ref())
        .map(|diag| diag.logs.clone());
    let message = failure.message(profile, logs.as_deref());
    tracing::error!(
        code = failure.exit_code(),
        reason = failure.reason_key(),
        "CEF did not initialise: {message}"
    );
    message_box::error(&crate::start_failure::title(), &message);
    failure.exit_code()
}

/// Everything decided before CEF starts: the project and its config (from `plan`, which
/// `cli::before_ui` checked), the profile, the pipe, the runtime.
fn prepare(
    cli: &Cli,
    plan: Option<&Plan>,
    exe: &Path,
    setup: CoreSetup,
) -> Option<(Launch, PathBuf, tokio::runtime::Runtime)> {
    let root = plan.and_then(|plan| plan.root.clone());
    let (mut config, trusted) = match &root {
        Some(root) => project::load_trusted(root).unwrap_or_else(|error| {
            tracing::error!(%error, root = %root.display(), "the project config cannot be read; showing the default grid");
            (default_config(), false)
        }),
        None => (default_config(), false),
    };
    if let Some(url) = plan.and_then(|plan| plan.urls.first()) {
        config.start_url = Some(url.clone());
    }
    // A URL on the command line always wins over the last pages (RB-092-04).
    crate::restore_last::set_url_on_command_line(plan.is_some_and(|plan| !plan.urls.is_empty()));
    // `%LOCALAPPDATA%\rBrowser`, or beside the executable in the portable mode (RB-010-15).
    let base = rb_config::local_dir()
        .unwrap_or_else(|| std::env::temp_dir().join(rb_config::LOCAL_APP_DIR));
    let profile = project::profile_dir(&base, root.as_deref());
    if let Err(error) = std::fs::create_dir_all(&profile) {
        tracing::error!(%error, profile = %profile.display(), "the browser profile cannot be created");
        return None;
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(core_workers::here())
        .thread_name("rb-core")
        .enable_all()
        .build()
        .inspect_err(|error| tracing::error!(%error, "the core runtime cannot start"))
        .ok()?;
    // Beside the executable; in the macOS bundle in `Contents/Resources` (RB-090-15).
    let ui_dir = crate::bundle::resource_dir(exe).map_or_else(
        || PathBuf::from(shell::UI_DIR),
        |dir| dir.join(shell::UI_DIR),
    );
    let launch = Launch {
        background: plan.map_or(cli.background, |plan| plan.background),
        title: launch::window_title(root.as_deref(), &setup.user.ui.title_bar),
        config,
        root,
        trusted,
        runtime: runtime.handle().clone(),
        pipe: pipe::create(),
        ui_dir,
        setup,
    };
    Some((launch, profile, runtime))
}

fn cef_path(path: &Path) -> CefString {
    CefString::from(path.to_string_lossy().as_ref())
}
