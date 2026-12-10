//! The run's findings file and the failures it names.

use std::time::Duration;

use rb_plugin_types::{
    CheckFailure, CheckSkip, CheckedView, FINDINGS_VERSION, Failure, FindingsFile, FindingsSummary,
    MessageParams, ViewId, codes,
};

use super::RunRequest;
use crate::checks::merge::{Report, merge};

/// The failure of a job the host could not run to its end (it panicked).
pub(super) fn host_failed(plugin: &str, view: Option<ViewId>) -> CheckFailure {
    CheckFailure {
        plugin: plugin.to_owned(),
        view,
        code: Some(codes::HOST_FAILED.to_owned()),
        params: MessageParams::new(),
    }
}

/// `failure` with the parameters its sentence needs (`{service}`, RB-080-98).
pub(super) fn failure_of(plugin: &str, view: Option<ViewId>, failure: &Failure) -> CheckFailure {
    CheckFailure {
        plugin: plugin.to_owned(),
        view,
        code: failure.code().map(str::to_owned),
        params: crate::checks::merge::without_user_info_params(&failure.params),
    }
}

/// What every file of a run shares: the request and the plugins it selected.
pub(super) struct Shell<'a> {
    pub(super) request: &'a RunRequest,
    pub(super) plugins: &'a [String],
}

impl Shell<'_> {
    /// The run's file with `reports` merged and `failures` named.
    pub(super) fn file(
        &self,
        reports: Vec<Report>,
        failures: Vec<CheckFailure>,
        skipped: Vec<CheckSkip>,
    ) -> FindingsFile {
        let request = self.request;
        let findings = merge(reports);
        FindingsFile {
            version: FINDINGS_VERSION,
            run_id: request.run_id.clone(),
            started_at: request.started_at,
            target: request.target,
            url: request.url.as_deref().map(rb_util::url::without_user_info),
            plugins: self.plugins.to_vec(),
            views: request
                .views
                .iter()
                .map(|view| CheckedView {
                    id: view.id,
                    breakpoint: view.breakpoint.clone(),
                })
                .collect(),
            summary: FindingsSummary::of(&findings),
            findings,
            failures,
            skipped,
        }
    }
}

pub(super) fn millis(elapsed: Duration) -> u64 {
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}
