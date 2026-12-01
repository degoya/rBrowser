//! A Lighthouse run over the breakpoints: one target after another (`plan`), each measured by
//! the sidecar (`sidecar`), its reports saved, its scores and findings read (`lhr`).
//!
//! **Output** (capability `out-write`, below `.rbrowser/out/lighthouse/`):
//! `<run>/<breakpoint>.html` and `.json` - Lighthouse's HTML report and JSON result -,
//! `<run>/run.json`, the summary the answer is, and `latest.json`, the same summary with the
//! scores of the run before it (`previous`), which the panel and `lighthouse_status` show. The
//! run id is the start time in UTC, `YYYYMMDD-HHMMSS`; a checks job's run adds its view,
//! `-v<view>` ([`check_run_id`], RB-100-10). Older runs stay until the retention
//! (`lighthouse.keepRuns`, applied after each run of the command or the tool - a check answers
//! findings and cannot ask the host to remove runs, so its runs go at the next of those) or the
//! history removes them through the host (`crate::reports`).
//!
//! Measuring and saving is `crate::measure`, the same for the command and the checks. A
//! breakpoint that fails (the page does not load, the report is too large) is listed under
//! `failures` and the run goes on; a cancelled job ends the run with `cancelled: true`. A check
//! saves the same run and ends with the failure instead (a page Lighthouse could not load names
//! its reason); the checks report its findings, so the check reports none itself.

use rb_plugin_api::{CheckContext, Failure, FailureKind, Finding, PluginHost, ViewId};
use serde_json::Value;

use crate::measure::{self, Plan};
use crate::plan::{self, Selection};
use crate::project::Project;
use crate::{PLUGIN_ID, error, settings};

/// The version of `run.json`.
pub const SUMMARY_VERSION: u32 = 1;
/// The summary of the newest run, below the plugin's out folder.
pub const LATEST: &str = "latest.json";

/// What a call asks for.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub breakpoints: Option<Vec<String>>,
    pub categories: Option<Vec<String>>,
    pub url: Option<String>,
    pub view: Option<u32>,
    /// Report the findings into the findings panel (the command).
    pub report: bool,
    /// The scope the call named (`$scope`, RB-099-10), kept in the summary.
    pub scope: Option<Value>,
}

/// `YYYYMMDD-HHMMSS` of a Unix time, in UTC.
#[must_use]
pub fn run_id(unix_seconds: u64) -> String {
    let days = i64::try_from(unix_seconds / 86_400).unwrap_or(0);
    let rest = unix_seconds % 86_400;
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The id of a check run (RB-100-10): [`run_id`], and `-v<view>` after it for the one view a
/// checks job measures - the checks run a job per view and several at once, so the views started
/// in the same second keep runs of their own.
#[must_use]
pub fn check_run_id(unix_seconds: u64, view: Option<ViewId>) -> String {
    match view {
        Some(view) => format!("{}-v{view}", run_id(unix_seconds)),
        None => run_id(unix_seconds),
    }
}

/// The project-relative path of `name` in the plugin's out folder.
#[must_use]
pub fn out_path(name: &str) -> String {
    format!(".rbrowser/out/{PLUGIN_ID}/{name}")
}

/// Runs Lighthouse over the breakpoints `request` selects; answers the summary.
///
/// # Errors
///
/// No breakpoint to measure, no sidecar or browser, or the reports cannot be written.
pub fn run(host: &mut dyn PluginHost, request: &Request) -> Result<Value, Failure> {
    let project = Project::read(host);
    let views = host.views()?;
    let selection = Selection {
        only: request.breakpoints.as_deref(),
        view: request.view,
        url: request.url.as_deref(),
    };
    let (targets, skipped) = plan::targets(&views, &project, &selection);
    if targets.is_empty() {
        return Err(error(FailureKind::NotFound, "no_targets"));
    }
    let categories = plan::categories(request.categories.as_deref(), &project);
    let throttling = settings::throttling(host);
    let started_at = host.now_unix_seconds();
    let every = |_: &str| true;
    let measured = measure::measure_all(
        host,
        &Plan {
            id: run_id(started_at),
            started_at,
            targets: &targets,
            skipped: &skipped,
            categories: &categories,
            throttling,
            url: request.url.as_deref(),
            scope: request.scope.as_ref(),
            enabled: &every,
            progress: true,
            latest: true,
        },
    )?;
    if request.report
        && !measured.findings.is_empty()
        && let Err(failure) = host.report_findings(&measured.findings)
    {
        host.log("warn", &format!("findings not reported: {failure}"));
    }
    Ok(measured.summary)
}

/// `check.run`: Lighthouse in the context's view (every breakpoint without one), its failed
/// audits of the rules switched on as findings. The measurement is saved as a run like the
/// command's (RB-100-10, [`check_run_id`]); its findings are the checks' to report. A Firefox or
/// WebKit view has no findings.
///
/// # Errors
///
/// No sidecar or browser, the context's view's run failed, or Lighthouse could not load its
/// page ([`measure::runtime_failure`]: `errors.page_not_loaded`, `errors.sign_in_required`).
pub fn check(host: &mut dyn PluginHost, ctx: &CheckContext) -> Result<Vec<Finding>, Failure> {
    let project = Project::read(host);
    let views = host.views()?;
    let selection = Selection {
        only: None,
        view: ctx.view,
        url: ctx.url.as_deref(),
    };
    let (targets, skipped) = plan::targets(&views, &project, &selection);
    // The one view a run names, of another engine: the runner shows it skipped, not "nothing
    // found" (RB-080-98).
    if let Some(view) = ctx
        .view
        .and_then(|id| views.iter().find(|view| view.id == id))
    {
        view.require_chromium("lighthouse")?;
    }
    for skip in &skipped {
        host.log(
            "info",
            &format!("{} skipped: {}", skip.breakpoint, skip.reason),
        );
    }
    if targets.is_empty() {
        return Ok(Vec::new());
    }
    let categories = plan::categories(None, &project);
    let throttling = settings::throttling(host);
    let started_at = host.now_unix_seconds();
    let enabled = |rule: &str| ctx.rules.iter().any(|on| on == rule);
    let asked = ctx.asked_url();
    let measured = measure::measure_all(
        host,
        &Plan {
            id: check_run_id(started_at, ctx.view),
            started_at,
            targets: &targets,
            skipped: &skipped,
            categories: &categories,
            throttling,
            url: asked.as_deref(),
            scope: None,
            enabled: &enabled,
            progress: false,
            latest: false,
        },
    )?;
    match measured.failure {
        // Without a view the check measures every breakpoint: the pages that loaded keep their
        // findings, the others are named in the log and in the saved run.
        Some(failure) if measured.loaded > 0 && failure.kind != FailureKind::Cancelled => {
            host.log("warn", &format!("a breakpoint was not measured: {failure}"));
            Ok(measured.findings)
        }
        Some(failure) => Err(failure),
        None => Ok(measured.findings),
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
