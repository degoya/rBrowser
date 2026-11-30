//! The comparison's failures as the status bar shows them (RB-110-19): `envcompare.error.*`
//! with their names, the English text (its MCP code in front) beside it.

use rb_ipc::CoreError;

use super::plan::PlanError;
use super::runs::RunError;

impl PlanError {
    /// The error as a notice shows it.
    pub fn core_error(&self) -> CoreError {
        let coded = |code: &str| CoreError::new(code, self.to_string());
        match self {
            Self::TooFewEnvironments => coded("envcompare.error.too_few_environments"),
            Self::UnknownEnvironment(id) => {
                coded("envcompare.error.unknown_environment").with("id", id.as_str())
            }
            Self::EnvironmentUrl(id) => {
                coded("envcompare.error.environment_url").with("id", id.as_str())
            }
            Self::BadPath(path) => coded("envcompare.error.bad_path").with("path", path.as_str()),
            Self::ForeignHost(url) => {
                coded("envcompare.error.foreign_host").with("url", url.as_str())
            }
            Self::Breakpoints(detail) => {
                coded("envcompare.error.breakpoints").with("detail", detail.as_str())
            }
        }
    }
}

impl RunError {
    /// The error as a notice shows it.
    pub fn core_error(&self) -> CoreError {
        let coded = |code: &str| CoreError::new(code, self.to_string());
        match self {
            Self::NoProject => coded("envcompare.error.no_project"),
            Self::Busy => coded("envcompare.error.busy"),
            Self::Plan(plan) => plan.core_error(),
            Self::NotFound(id) => coded("envcompare.error.not_found").with("id", id.as_str()),
            Self::Failed(detail) => {
                coded("envcompare.error.failed").with("detail", detail.as_str())
            }
        }
    }
}

#[cfg(test)]
#[path = "coded_tests.rs"]
mod tests;
