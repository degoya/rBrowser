//! What a run runs: the plugins it selects, the rules each describes and the policy keeps, and
//! each finding held to them.

use std::collections::BTreeMap;
use std::sync::Arc;

use rb_plugin_types::{
    CheckContext, CheckFailure, Failure, Finding, MessageParams, RuleInfo, codes,
};
use tokio::{sync::Semaphore, task::JoinSet};

use super::file::{failure_of, host_failed};
use super::{CheckRunner, RunView};
use crate::checks::{
    CheckSource,
    jobs::Job,
    merge::Report,
    progress::{JobProgress, JobState, SkipReason},
};

/// Runs `jobs` with at most `limit` at once; the answers in the jobs' order, `None` for a job
/// that panicked - so an answer never moves to another job's place.
async fn bounded<T: Send + 'static>(limit: usize, jobs: Vec<Job<T>>) -> Vec<Option<T>> {
    let count = jobs.len();
    let gate = Arc::new(Semaphore::new(limit.max(1)));
    let mut set = JoinSet::new();
    for (index, job) in jobs.into_iter().enumerate() {
        let gate = Arc::clone(&gate);
        set.spawn(async move {
            let _permit = gate.acquire_owned().await;
            (index, job.await)
        });
    }
    let mut answers: Vec<Option<T>> = std::iter::repeat_with(|| None).take(count).collect();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((index, answer)) => {
                if let Some(slot) = answers.get_mut(index) {
                    *slot = Some(answer);
                }
            }
            Err(error) => tracing::warn!(%error, "a check job ended without an answer"),
        }
    }
    answers
}

/// One plugin with the rules it runs.
pub(super) struct Planned {
    pub(super) source: Arc<dyn CheckSource>,
    pub(super) rules: BTreeMap<String, RuleInfo>,
}

impl CheckRunner {
    /// Asks each plugin for its rules and keeps those the policy runs; a plugin that fails to
    /// answer or runs no rule gets one row of its own in the table (no view).
    pub(super) async fn plan(
        &self,
        selected: Vec<Arc<dyn CheckSource>>,
        failures: &mut Vec<CheckFailure>,
    ) -> (Vec<Planned>, Vec<JobProgress>) {
        let described: Vec<Option<Result<Vec<RuleInfo>, Failure>>> = bounded(
            self.parallel,
            selected
                .iter()
                .map(|source| {
                    let source = Arc::clone(source);
                    Box::pin(async move { source.describe().await }) as Job<_>
                })
                .collect(),
        )
        .await;
        let mut planned = Vec::new();
        let mut table = Vec::new();
        for (source, rules) in selected.into_iter().zip(described) {
            let plugin = source.plugin_id().to_owned();
            match rules {
                Some(Ok(rules)) => {
                    let rules: BTreeMap<String, RuleInfo> = rules
                        .into_iter()
                        .filter(|rule| self.policy.enabled(&qualified(&source, &rule.id)))
                        .map(|rule| (rule.id.clone(), rule))
                        .collect();
                    if rules.is_empty() {
                        let state = JobState::skipped(SkipReason::RulesOff);
                        table.push(JobProgress::new(&plugin, None, state));
                    } else {
                        planned.push(Planned { source, rules });
                    }
                }
                Some(Err(failure)) => {
                    tracing::warn!(
                        plugin,
                        code = failure.code().unwrap_or("-"),
                        %failure,
                        "a check plugin did not describe its rules; it does not run"
                    );
                    let state = JobState::Failed {
                        code: failure.code().map(str::to_owned),
                        params: failure.params.clone(),
                    };
                    table.push(JobProgress::new(&plugin, None, state));
                    failures.push(failure_of(&plugin, None, &failure));
                }
                None => {
                    tracing::warn!(
                        plugin,
                        code = codes::HOST_FAILED,
                        "describing a check plugin's rules panicked; it does not run"
                    );
                    table.push(JobProgress::new(&plugin, None, JobState::host_failed()));
                    failures.push(host_failed(&plugin, None));
                }
            }
        }
        (planned, table)
    }

    /// One finding held to its plugin's rules and the policy; `None` drops it.
    pub(super) fn report(
        &self,
        plan: &Planned,
        view: Option<&RunView>,
        ctx: &CheckContext,
        mut finding: Finding,
    ) -> Option<Report> {
        let rule = plan.rules.get(&finding.rule)?;
        let rule_id = qualified(&plan.source, &rule.id);
        let severity = self.policy.severity(&rule_id, finding.severity)?;
        // Matched and kept without user info (RB-099-45).
        finding.url = (finding.url.take().or_else(|| ctx.url.clone()))
            .map(|url| rb_util::url::without_user_info(&url));
        if self.policy.ignored(
            &rule_id,
            finding.url.as_deref(),
            finding.selector.as_deref(),
        ) {
            return None;
        }
        Some(Report {
            plugin: plan.source.plugin_id().to_owned(),
            rule_id,
            shared_id: rule.shared_id.clone(),
            help_url: rule.help_url.clone(),
            severity,
            view: view.map(|view| view.id).or(finding.view),
            breakpoint: view.and_then(|view| view.breakpoint.clone()),
            finding,
        })
    }
}

fn qualified(source: &Arc<dyn CheckSource>, rule: &str) -> String {
    format!("{}.{rule}", source.plugin_id())
}

/// The sources `asked` names (all without a list); a name no source has is a failure.
pub(super) fn select(
    sources: &[Arc<dyn CheckSource>],
    asked: Option<&[String]>,
    failures: &mut Vec<CheckFailure>,
) -> Vec<Arc<dyn CheckSource>> {
    let Some(asked) = asked else {
        return sources.to_vec();
    };
    for name in asked {
        if !sources.iter().any(|source| source.plugin_id() == name) {
            failures.push(CheckFailure {
                plugin: name.clone(),
                view: None,
                code: Some(codes::NOT_FOUND.to_owned()),
                params: MessageParams::new(),
            });
        }
    }
    sources
        .iter()
        .filter(|source| asked.iter().any(|name| name == source.plugin_id()))
        .cloned()
        .collect()
}
