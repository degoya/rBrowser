//! The engine comparison's failures as the status bar shows them (RB-110-19):
//! `enginecompare.error.*` with their names, the English text (its MCP code in front) beside it.

use rb_ipc::CoreError;

use super::plan::PlanError;
use super::run::EngineRunError;

impl PlanError {
    /// The error as a notice shows it.
    pub fn core_error(&self) -> CoreError {
        let coded = |code: &str| CoreError::new(code, self.to_string());
        match self {
            Self::UnknownEngine(engine) => {
                coded("enginecompare.error.unknown_engine").with("engine", engine.as_str())
            }
            Self::NoBreakpoint => coded("enginecompare.error.no_breakpoint"),
            Self::UnknownBreakpoint(id) => {
                coded("enginecompare.error.unknown_breakpoint").with("id", id.as_str())
            }
            Self::BadUrl(url) => coded("enginecompare.error.bad_url").with("url", url.as_str()),
            Self::Emulation(detail) => {
                coded("enginecompare.error.emulation").with("detail", detail.as_str())
            }
            Self::UrlRefused(detail) => {
                coded("enginecompare.error.url_refused").with("detail", detail.as_str())
            }
        }
    }
}

impl EngineRunError {
    /// The error as a notice shows it.
    pub fn core_error(&self) -> CoreError {
        let coded = |code: &str| CoreError::new(code, self.to_string());
        match self {
            Self::NoProject => coded("enginecompare.error.no_project"),
            Self::Busy => coded("enginecompare.error.busy"),
            Self::Plan(plan) => plan.core_error(),
            Self::Failed(detail) => {
                coded("enginecompare.error.failed").with("detail", detail.as_str())
            }
        }
    }
}

#[cfg(test)]
#[path = "coded_tests.rs"]
mod tests;
