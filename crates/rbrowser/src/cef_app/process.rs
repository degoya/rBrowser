//! The process: every one starts in [`run`] - CEF's child processes leave at once, the browser
//! process reads its command line, settings and log, prepares the launch, runs CEF's message
//! loop and shuts down in order.

use std::time::Duration;

use cef::*;
use clap::Parser;

#[cfg(target_os = "linux")]
use super::linux;
use super::{
    EXIT_WSL_SHARE, LAUNCH, RbApp, SWITCHES, cef_log, cef_path, leftovers, prepare, start,
    start_failed,
};
use crate::cli::{Cli, Command};
use crate::control::{CoreSetup, settings};
use crate::{launch, project};

/// Every process starts here; CEF's child processes (`--type=...`) leave at once.
pub(super) fn run(
    main_args: &MainArgs,
    command_line: &CommandLine,
    sandbox_info: *mut u8,
    sandboxed: bool,
) -> i32 {
    let mut app = RbApp::new();
    let child = command_line.has_switch(Some(&CefString::from("type"))) != 0;
    if child {
        return execute_process(Some(main_args), Some(&mut app), sandbox_info);
    }
    crate::cef_runtime::start::adopt_installation();
    // The start the timing counter `startup.firstView` counts from (RB-090-32).
    rb_util::perf::mark_start();
    // The terminal of rbrowser.com or the calling shell, until the window opens (RB-010-11).
    crate::cli::console::attach();
    // An older Finder adds `-psn_...` to an app it starts (macOS); no parser knows it.
    let cli = match Cli::try_parse_from(crate::bundle::without_process_serial(std::env::args_os()))
    {
        Ok(cli) => cli,
        Err(error) => {
            let _ = error.print();
            return error.exit_code();
        }
    };

    // The log first (RB-010-10): until then `tracing` events go nowhere.
    let user = settings::load_user();
    // Inside the local folder, so the portable mode moves the logs too (RB-010-15).
    let diag = rb_config::local_dir().map(|dir| rb_diag::DiagPaths::under(&dir));
    let log_settings = settings::log_settings(&user.settings);
    let mut _log = diag.as_ref().and_then(|paths| {
        rb_diag::init(&rb_diag::LogConfig::new(paths, &log_settings))
            .inspect_err(|error| eprintln!("rBrowser: the log cannot be written: {error}"))
            .ok()
    });
    // `logs.level` changes at runtime from the settings window (RB-010-08).
    if let Some(guard) = &_log {
        crate::settings_window::set_log_handle(guard.handle());
    }
    user.log();
    // RB-091-04: before anything loads a plugin - whether this installation ran before (its user
    // settings are there), `--install-all-bundled-plugins`, and whether the first-run wizard may
    // ask (RB-091-05), whose answer the choice then waits for.
    crate::plugins::bundle::record_start(
        cli.install_all_bundled_plugins,
        user.path.as_deref().is_some_and(std::path::Path::is_file),
        user.settings.ui.first_run_wizard,
    );
    if let Some(Command::Diagnostics(args)) = &cli.command {
        return crate::control::diagnostics_cli(args, cli.project.as_deref());
    }
    // `init`, `--reload` and the hand-over to a running instance (RB-010-11); the plan goes on
    // into the launch, over the user settings read above.
    let plan = match crate::cli::before_ui(&cli, &user.settings) {
        Ok(plan) => plan,
        Err(code) => return code,
    };

    let exe = rb_util::program::exe().unwrap_or_default();
    if project::is_wsl_share(&exe) {
        tracing::error!(exe = %exe.display(), "rBrowser does not run from the WSL share; copy it to a local folder");
        eprintln!("rbrowser: rBrowser does not run from the WSL share; copy it to a local folder");
        return EXIT_WSL_SHARE;
    }
    // An interrupted self-update is ended or taken back before any window, and this window takes
    // its share of the instance lock the updater waits on (RB-090-14).
    if let Some(code) = crate::updates::before_window() {
        return code;
    }
    // An own CEF runtime starts from its copy, before CEF initialises (RB-100-11).
    if let Some(code) = crate::cef_runtime::start::before_cef(&user.settings, sandboxed, &mut _log)
    {
        return code;
    }
    // Read before CEF starts: the global context and every session's are made with it.
    crate::sessions::set_persist_session_cookies(user.settings.sessions.persist_session_cookies);
    // The app opens its window: the terminal is free again (rbrowser.com sees its pipes end).
    crate::cli::console::release();
    let setup = CoreSetup {
        user_load_failed: user.error.is_some(),
        user: user.settings,
        user_path: user.path,
        diag,
        cef_build: Some(crate::control::cef_age::embedded_build()),
    };
    let Some(launch) = prepare(&cli, plan.as_ref(), &exe, setup) else {
        return 1;
    };
    let setting = launch.0.setup.user.engines.chromium.sandbox;
    if sandboxed && !setting {
        tracing::warn!("the Chromium sandbox is off (setting engines.chromium.sandbox)");
    }
    let sandbox = sandboxed && !cli.no_sandbox && setting;
    // Linux: a sandbox that cannot start says how to fix it, not Chromium's abort (RB-097-05).
    #[cfg(target_os = "linux")]
    if sandbox && let Some(code) = linux::sandbox_stops(&exe) {
        return code;
    }
    tracing::info!(sandbox, profile = %launch.1.display(), "starting CEF");
    let cef_log = launch.0.setup.diag.as_ref().map_or_else(
        || launch.1.join(rb_diag::paths::CEF_LOG_FILE_NAME),
        rb_diag::DiagPaths::cef_log_file,
    );
    // CEF never rotates its log: it keeps to the core log's size, trimmed now and once a minute
    // by the rotation the settings give (RB-099-07).
    let rotation = _log.as_ref().map_or_else(
        || rb_diag::rotate::SharedRotation::new(log_settings.rotation()),
        |guard| guard.handle().rotation(),
    );
    cef_log::keep_small(&cef_log, rotation);
    let mut switches = launch::browser_switches(
        launch.0.pipe.map(|ends| ends.switch_value()).as_deref(),
        &launch.0.config.network,
    );
    // The person's unpacked extensions and the installed Web Store ones, checked now and
    // loaded for the instance (RB-080-06, RB-080-23); the person's from rBrowser's copies of
    // their confirmed files (RB-100-14).
    let extensions =
        crate::extensions::start::launch_plan(&launch.0.setup.user.engines.chromium.extensions);
    switches.extend(crate::extensions::start::switches(&extensions));
    crate::extensions::start::record(extensions);
    if SWITCHES.set(switches).is_err() {
        return 1;
    }
    let ret = execute_process(Some(main_args), Some(&mut app), sandbox_info);
    if ret >= 0 {
        return ret;
    }
    let (launch, profile, runtime) = (launch.0, launch.1, launch.2);
    if LAUNCH.set(launch).is_err() {
        return 1;
    }
    // Named sessions keep their data under the profile too (RB-020-07).
    crate::sessions::set_profile(profile.clone());
    let settings = Settings {
        no_sandbox: i32::from(!sandbox),
        root_cache_path: cef_path(&profile),
        cache_path: cef_path(&profile.join(crate::sessions::DEFAULT_CACHE_DIR)),
        // Session cookies end with the app unless the user keeps them (RB-020-07).
        persist_session_cookies: i32::from(crate::sessions::persist_session_cookies()),
        log_file: cef_path(&cef_log),
        log_severity: cef_log::severity(log_settings.level),
        // The render views of a sitemap capture or an environment comparison are windowless
        // browsers (RB-090-83, `render_views.rs`): a hidden target paints no frame to capture.
        windowless_rendering_enabled: 1,
        ..Default::default()
    };
    if initialize(
        Some(main_args),
        Some(&settings),
        Some(&mut app),
        sandbox_info,
    ) != 1
    {
        return start_failed(&profile);
    }
    run_message_loop();
    // RB-091-08: a plugin load still waiting for the wizard's choice waits no longer, and none
    // starts while the app quits.
    crate::analyzer::plugins::abandon();
    // `updates.autoInstall = onQuit`: a ready download goes to the updater, which switches once
    // this process is gone; never waits for a download (RB-090-14).
    crate::updates::on_quit();
    start::stop();
    crate::mcp::shutdown();
    crate::cdp_proxy::shutdown();
    crate::portal::app::shutdown();
    // A video export or conversion stops and removes its half-written file (RB-090-52).
    crate::video::convert_queue::shutdown();
    // The engines first: WebKit closes its windows over the sidecar, which must still run.
    // Both before `CefShutdown`, which comes last (RB-080-91, `teardown.rs`).
    crate::engines::shutdown(&runtime);
    crate::sidecar::shutdown(&runtime);
    shutdown();
    runtime.shutdown_timeout(Duration::from_secs(1));
    // Nothing of this process keeps the program folder in use (RB-099-32).
    leftovers::end();
    // `app.restart` (RB-094-23): the profile is free now, the next start may take it.
    crate::restart::relaunch_if_requested();
    0
}
