//! Measuring targets and saving them as a run: the one path of the command `run` and of
//! `check.run` (RB-100-10), so a checks run leaves runs the history, the retention and the bar
//! under the views read like any other.
//!
//! Each target in turn is measured by the sidecar (`sidecar`), its reports saved as
//! `<run>/<file>.json` and `.html` and its scores and findings read (`lhr`); the run's summary
//! goes to `<run>/run.json` and - for the command's runs ([`Plan::latest`]) - to `latest.json`,
//! with the scores of the run before it (`previous`). A checks run measures each view on its own
//! and at once, so its runs neither read nor write `latest.json`. A page Lighthouse could not load
//! (`runtimeError`) is saved like any other, its code kept in its entry and no findings taken
//! from it; [`runtime_failure`] says why for a check.

use rb_plugin_api::{Failure, FailureKind, Finding, PluginHost};
use serde_json::{Value, json};

use crate::plan::{Skipped, Target};
use crate::run::{LATEST, SUMMARY_VERSION, out_path};
use crate::sidecar::{self, Ended, MAX_REPORT_BYTES};
use crate::{error, lhr};

/// Chromium's error for a page that asks for a sign-in the browser could not give.
pub const SIGN_IN_NET_ERROR: &str = "net::ERR_INVALID_AUTH_CREDENTIALS";
/// The status of a page that asks for a sign-in.
pub const SIGN_IN_STATUS: u16 = 401;

/// What one run measures and how.
pub struct Plan<'a> {
    /// The run id: the folder below the plugin's out folder.
    pub id: String,
    pub started_at: u64,
    pub targets: &'a [Target],
    pub skipped: &'a [Skipped],
    pub categories: &'a [String],
    pub throttling: &'a str,
    /// The page the call asked for, kept in the summary.
    pub url: Option<&'a str>,
    /// The scope the call named, kept in the summary.
    pub scope: Option<&'a Value>,
    /// The rules whose failed audits become findings.
    pub enabled: &'a dyn Fn(&str) -> bool,
    /// Whether the host hears the progress per target (the command and the tool; the checks
    /// show their own).
    pub progress: bool,
    /// Whether the run is compared with `latest.json` and becomes it: the command's and the
    /// tool's runs, not a checks run's.
    pub latest: bool,
}

/// What a run measured.
#[derive(Debug)]
pub struct Measured {
    /// The summary, as `run.json` holds it.
    pub summary: Value,
    pub findings: Vec<Finding>,
    /// The first target that was not measured, as a failure - its page did not load, the
    /// sidecar failed, the run was cancelled. A check ends with it; a run lists it.
    pub failure: Option<Failure>,
    /// How many targets were measured with their page loaded.
    pub loaded: usize,
}

/// Measures one target: its report and its LHR text.
fn measure(
    host: &mut dyn PluginHost,
    target: &Target,
    throttling: &str,
    categories: &[String],
) -> Result<Result<(lhr::Report, String, String), String>, Failure> {
    let settings = target.settings(throttling, categories);
    let job = sidecar::start(host, &target.url, &target.breakpoint, &settings)?;
    let ended = sidecar::wait(host, &job, &target.breakpoint);
    let outcome = match ended {
        Ok(Ended::Done {
            json_bytes,
            html_bytes,
            ..
        }) if json_bytes > MAX_REPORT_BYTES || html_bytes > MAX_REPORT_BYTES => {
            Ok(Err("too_large".to_owned()))
        }
        Ok(Ended::Done { .. }) => {
            let json = sidecar::report(host, &job, "json");
            let html = json.and_then(|json| Ok((json, sidecar::report(host, &job, "html")?)));
            match html {
                Ok((json, html)) => match lhr::parse(&json) {
                    Ok(report) => Ok(Ok((report, json, html))),
                    Err(reason) => Ok(Err(format!("unreadable result: {reason}"))),
                },
                Err(failure) => Err(failure),
            }
        }
        Ok(Ended::Failed { message }) => Ok(Err(message)),
        Ok(Ended::Cancelled) => Err(Failure::new(FailureKind::Cancelled)),
        Err(failure) => Err(failure),
    };
    sidecar::release(host, &job);
    outcome
}

/// The `previous` part of a summary: the run id and scores of the summary in `latest.json`.
fn previous(host: &mut dyn PluginHost) -> Value {
    let Ok(bytes) = host.project_read(&out_path(LATEST)) else {
        return Value::Null;
    };
    let Ok(latest) = serde_json::from_slice::<Value>(&bytes) else {
        return Value::Null;
    };
    let breakpoints: Vec<Value> = latest["breakpoints"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|entry| json!({ "breakpoint": entry["breakpoint"], "scores": entry["scores"] }))
        .collect();
    json!({ "runId": latest["runId"], "breakpoints": breakpoints })
}

fn skipped_json(skipped: &[Skipped]) -> Vec<Value> {
    skipped
        .iter()
        .map(|skip| {
            json!({ "breakpoint": skip.breakpoint, "view": skip.view, "engine": skip.engine,
                "reason": skip.reason })
        })
        .collect()
}

/// Saves one measured target's reports in run `id`; answers its entry of the summary.
fn save(
    host: &mut dyn PluginHost,
    id: &str,
    target: &Target,
    measured: (&lhr::Report, &str, &str),
    findings: usize,
) -> Result<Value, Failure> {
    let (report, json, html) = measured;
    let name = target.file_name();
    let (json_path, html_path) = (format!("{id}/{name}.json"), format!("{id}/{name}.html"));
    host.out_write(&json_path, json.as_bytes())?;
    host.out_write(&html_path, html.as_bytes())?;
    Ok(json!({
        "breakpoint": target.breakpoint, "view": target.view,
        "width": target.width, "height": target.height, "dpr": target.dpr,
        "formFactor": if target.mobile { "mobile" } else { "desktop" },
        "url": target.url, "finalUrl": report.final_url,
        "scores": report.scores, "metrics": report.metrics,
        "runtimeError": report.runtime_error,
        "report": out_path(&html_path), "json": out_path(&json_path),
        "findings": findings,
    }))
}

/// Why Lighthouse could not measure `report`'s page, `None` when it could: the reason is the
/// `net::` error of Lighthouse's message, else its status (`HTTP 500`), else the message, else
/// the code. A page that asks for a sign-in - [`SIGN_IN_NET_ERROR`] or [`SIGN_IN_STATUS`] - is
/// `errors.sign_in_required`, any other `errors.page_not_loaded`; both carry the code.
#[must_use]
pub fn runtime_failure(report: &lhr::Report) -> Option<Failure> {
    let code = report.runtime_error.as_deref()?;
    let message = report.runtime_message.as_deref().unwrap_or_default();
    let net = lhr::net_error(message);
    let status = lhr::status_code(message);
    let reason = match (net, status) {
        (Some(net), _) => net.to_owned(),
        (None, Some(status)) => format!("HTTP {status}"),
        (None, None) if !message.is_empty() => message.to_owned(),
        (None, None) => code.to_owned(),
    };
    let failure = if net == Some(SIGN_IN_NET_ERROR) || status == Some(SIGN_IN_STATUS) {
        error(FailureKind::AccessDenied, "sign_in_required")
    } else {
        error(FailureKind::Other, "page_not_loaded")
    };
    Some(
        failure
            .with_param("code", code)
            .with_param("reason", reason),
    )
}

/// Measures `plan`'s targets one after another and saves them as run `plan.id`.
///
/// # Errors
///
/// The first target fails before anything was measured (no sidecar or browser), or a report or
/// the summary cannot be written.
pub fn measure_all(host: &mut dyn PluginHost, plan: &Plan<'_>) -> Result<Measured, Failure> {
    let id = plan.id.as_str();
    let previous = if plan.latest {
        previous(host)
    } else {
        Value::Null
    };
    let total = u32::try_from(plan.targets.len()).unwrap_or(u32::MAX);
    let mut breakpoints = Vec::new();
    let mut failures = Vec::new();
    let mut findings: Vec<Finding> = Vec::new();
    let mut first: Option<Failure> = None;
    let mut loaded = 0;
    let mut version = String::new();
    let mut cancelled = false;
    for (done, target) in (1..).zip(plan.targets) {
        match measure(host, target, plan.throttling, plan.categories) {
            Ok(Ok((report, json, html))) => {
                let not_loaded = runtime_failure(&report);
                let found = if not_loaded.is_some() {
                    Vec::new()
                } else {
                    loaded += 1;
                    lhr::findings(&report, target.view, &target.url, plan.enabled)
                };
                let entry = save(
                    host,
                    id,
                    target,
                    (&report, json.as_str(), html.as_str()),
                    found.len(),
                )?;
                breakpoints.push(entry);
                version.clone_from(&report.lighthouse_version);
                if first.is_none() {
                    first = not_loaded;
                }
                findings.extend(found);
            }
            Ok(Err(reason)) => {
                failures.push(
                    json!({ "breakpoint": target.breakpoint, "view": target.view, "reason": reason }),
                );
                if first.is_none() {
                    first = Some(
                        error(FailureKind::Other, "sidecar_failed").with_param("reason", reason),
                    );
                }
            }
            Err(failure) if failure.kind == FailureKind::Cancelled => {
                cancelled = true;
                if first.is_none() {
                    first = Some(failure);
                }
                break;
            }
            Err(failure) if breakpoints.is_empty() && failures.is_empty() => return Err(failure),
            Err(failure) => {
                failures.push(json!({
                    "breakpoint": target.breakpoint, "view": target.view,
                    "reason": failure.code().unwrap_or("failed"),
                }));
                if first.is_none() {
                    first = Some(failure);
                }
            }
        }
        if plan.progress {
            host.report_progress(done, total);
        }
    }
    let summary = json!({
        "version": SUMMARY_VERSION, "runId": id, "startedAt": plan.started_at,
        "lighthouseVersion": version, "categories": plan.categories,
        "throttling": plan.throttling, "url": plan.url, "scope": plan.scope,
        "breakpoints": breakpoints, "skipped": skipped_json(plan.skipped),
        "failures": failures, "cancelled": cancelled, "previous": previous,
        "findings": findings.len(),
    });
    let text = serde_json::to_vec_pretty(&summary).unwrap_or_default();
    host.out_write(&format!("{id}/run.json"), &text)?;
    if plan.latest {
        host.out_write(LATEST, &text)?;
    }
    Ok(Measured {
        summary,
        findings,
        failure: first,
        loaded,
    })
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
