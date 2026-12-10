//! Runs the check plugins: each describes its rules, then runs those switched on in every view
//! of the target - at most `checks.parallel` runs at once - and the findings are held to the
//! policy and merged. A plugin that fails is named in the run's failures - and in the log, with
//! its reason; the run goes on. A view whose engine the plugin cannot serve is skipped, no
//! failure (RB-080-98), and so is a job whose plugin cannot check the page the run asked for
//! (`url`, RB-099-42), with the plugin's reason, or by the host before the call for a plugin not
//! following `url` (RB-099-44). Every plugin x view job's state goes to the run's sink as it
//! changes, with the findings so far whenever a plugin is through (RB-080-89). What runs is
//! planned in `plan`, the run's file and failures are `file`.

use std::sync::{Arc, Mutex};

use rb_plugin_types::{
    CheckContext, CheckSkip, CheckTarget, Failure, Finding, FindingsFile, SKIP_ENGINE, SKIP_URL,
    ViewId, codes,
};

use super::{
    CheckSource,
    jobs::{Ended, Job, run_jobs},
    merge::Report,
    policy::{ChecksPolicy, ChecksSettings},
    progress::{JobProgress, JobState, RunControl, RunOutcome, SkipReason},
};

mod file;
mod plan;

use file::{Shell, failure_of, host_failed, millis};
use plan::select;

/// One view of the target, as the application knows it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RunView {
    pub id: ViewId,
    /// The breakpoint id it shows; `None` for a free size.
    pub breakpoint: Option<String>,
    /// The URL it shows, when it is one to check.
    pub url: Option<String>,
    /// The page it shows, whatever its scheme (`file:` too): the job's `$viewUrl` (RB-099-43).
    pub page: Option<String>,
}

/// What to run.
#[derive(Clone, Debug, Default)]
pub struct RunRequest {
    /// [`super::run_id`] of the start.
    pub run_id: String,
    /// Unix seconds.
    pub started_at: u64,
    pub target: CheckTarget,
    /// The target's views; empty runs once without a view (the CLI against a URL).
    pub views: Vec<RunView>,
    /// The URL asked for; the views' own when `None`.
    pub url: Option<String>,
    /// Only these plugins; every given source when `None`.
    pub plugins: Option<Vec<String>>,
    /// Arguments for every plugin, JSON text.
    pub args: String,
}

/// The runner, with the settings of one run.
pub struct CheckRunner {
    policy: ChecksPolicy,
    parallel: usize,
}

impl CheckRunner {
    /// A runner holding `settings` (parallel limit, rule overrides, ignore patterns).
    #[must_use]
    pub fn new(settings: &ChecksSettings) -> Self {
        Self {
            policy: ChecksPolicy::new(settings),
            parallel: settings.parallel(),
        }
    }

    /// Runs `sources` (the enabled check plugins) as `request` says.
    pub async fn run(&self, sources: &[Arc<dyn CheckSource>], request: RunRequest) -> FindingsFile {
        self.run_with(sources, request, &RunControl::default())
            .await
            .file
    }

    /// Runs `sources` as `request` says, telling `control`'s sink every change of a plugin x
    /// view job and the findings so far whenever a plugin is through; `control`'s cancel stops
    /// it with what the finished jobs found (RB-080-89).
    pub async fn run_with(
        &self,
        sources: &[Arc<dyn CheckSource>],
        request: RunRequest,
        control: &RunControl,
    ) -> RunOutcome {
        let mut failures = Vec::new();
        let mut skipped: Vec<CheckSkip> = Vec::new();
        let selected = select(sources, request.plugins.as_deref(), &mut failures);
        let plugins: Vec<String> = selected
            .iter()
            .map(|source| source.plugin_id().to_owned())
            .collect();
        let views: Vec<Option<&RunView>> = if request.views.is_empty() {
            vec![None]
        } else {
            request.views.iter().map(Some).collect()
        };

        let (planned, mut table) = self.plan(selected, &mut failures).await;
        let mut jobs = Vec::new();
        let mut contexts = Vec::new();
        for (plan, view) in planned
            .iter()
            .flat_map(|plan| views.iter().map(move |view| (plan, *view)))
        {
            let ctx = CheckContext {
                view: view.map(|view| view.id),
                url: request
                    .url
                    .clone()
                    .or_else(|| view.and_then(|view| view.url.clone())),
                rules: plan.rules.keys().cloned().collect(),
                // The page asked for, marked so a plugin tells it from the view's own (RB-099-42),
                // and the view's page beside it (RB-099-43).
                args: CheckContext::args_asking(
                    &request.args,
                    request.url.as_deref(),
                    view.and_then(|view| view.page.as_deref()),
                ),
            };
            let source = Arc::clone(&plan.source);
            let job_ctx = ctx.clone();
            // A plugin that does not follow `url` reads its view's page: for another page the
            // host skips it as `views_page_only()` would, before it is called (RB-099-44).
            let skip = if source.follows_url() {
                None
            } else {
                ctx.views_page_only().err()
            };
            jobs.push(match skip {
                Some(skip) => Box::pin(async move { Err::<Vec<Finding>, _>(skip) }) as Job<_>,
                None => Box::pin(async move { source.run(job_ctx).await }) as Job<_>,
            });
            table.push(JobProgress::new(
                plan.source.plugin_id(),
                ctx.view,
                JobState::Queued,
            ));
            contexts.push((plan, view, ctx));
        }
        let first_job = table.len() - contexts.len();
        let tell = |table: &[JobProgress], partial: Option<&FindingsFile>| {
            if let Some(sink) = &control.sink {
                sink.update(table, partial);
            }
        };
        tell(&table, None);

        let shell = Shell {
            request: &request,
            plugins: &plugins,
        };
        let table = Mutex::new(table);
        let mut reports: Vec<Report> = Vec::new();
        run_jobs(
            self.parallel,
            jobs,
            &control.cancel,
            |index| {
                let mut table = rb_util::lock(&table);
                table[first_job + index].state = JobState::Running;
                tell(&table, None);
            },
            |index, ended: Ended<Result<Vec<Finding>, Failure>>| {
                let (plan, view, ctx) = &contexts[index];
                let mut table = rb_util::lock(&table);
                let row = &mut table[first_job + index];
                match ended {
                    Ended::Answered(Ok(found), elapsed) => {
                        let kept: Vec<Report> = found
                            .into_iter()
                            .filter_map(|finding| self.report(plan, *view, ctx, finding))
                            .collect();
                        row.state = JobState::Done {
                            findings: kept.len(),
                        };
                        row.elapsed_ms = Some(millis(elapsed));
                        reports.extend(kept);
                    }
                    Ended::Answered(Err(failure), elapsed) => {
                        let plugin = plan.source.plugin_id();
                        row.state = JobState::ended_by(&failure, ctx.view);
                        row.elapsed_ms = Some(millis(elapsed));
                        if let JobState::Skipped {
                            reason: SkipReason::Url,
                            code,
                            ..
                        } = &row.state
                        {
                            skipped.push(CheckSkip {
                                plugin: plugin.to_owned(),
                                view: ctx.view,
                                reason: SKIP_URL.to_owned(),
                                engine: None,
                            });
                            tracing::info!(
                                plugin,
                                view = ?ctx.view,
                                code = code.as_deref().unwrap_or("-"),
                                "a check plugin cannot check the page asked for; skipped"
                            );
                        } else if let JobState::Skipped {
                            engine: Some(engine),
                            ..
                        } = &row.state
                        {
                            skipped.push(CheckSkip {
                                plugin: plugin.to_owned(),
                                view: ctx.view,
                                reason: SKIP_ENGINE.to_owned(),
                                engine: Some(engine.clone()),
                            });
                            tracing::info!(
                                plugin,
                                view = ?ctx.view,
                                engine,
                                "a check plugin cannot serve the view's engine; skipped"
                            );
                        } else {
                            tracing::warn!(
                                plugin,
                                view = ?ctx.view,
                                code = failure.code().unwrap_or("-"),
                                params = ?failure.params,
                                "a check plugin failed; its findings are missing"
                            );
                            failures.push(failure_of(plugin, ctx.view, &failure));
                        }
                    }
                    Ended::Panicked => {
                        let plugin = plan.source.plugin_id();
                        tracing::warn!(
                            plugin,
                            view = ?ctx.view,
                            code = codes::HOST_FAILED,
                            "a check job panicked; the plugin's findings in this view are missing"
                        );
                        row.state = JobState::host_failed();
                        failures.push(host_failed(plugin, ctx.view));
                    }
                    Ended::Cancelled => {
                        row.state = JobState::skipped(SkipReason::Cancelled);
                    }
                }
                let plugin = plan.source.plugin_id();
                let through = table
                    .iter()
                    .filter(|job| job.plugin == plugin)
                    .all(|job| job.state.ended());
                if through && !control.cancel.is_cancelled() {
                    let partial = shell.file(reports.clone(), failures.clone(), skipped.clone());
                    tell(&table, Some(&partial));
                } else {
                    tell(&table, None);
                }
            },
        )
        .await;
        RunOutcome {
            file: shell.file(reports, failures, skipped),
            jobs: rb_util::mutex_into_inner(table),
            cancelled: control.cancel.is_cancelled(),
        }
    }
}

#[cfg(test)]
mod follows_tests;
#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
