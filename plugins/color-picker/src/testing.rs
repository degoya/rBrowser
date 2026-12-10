//! A host for the native tests: CDP answers by method, evaluate answers by view, views and
//! settings in memory, and every call recorded (as peek's, `plugins/peek/src/testing.rs`).

use std::collections::{BTreeMap, VecDeque};

use rb_plugin_api::{
    Capability, Failure, FailureKind, Finding, HttpRequest, HttpResponse, PluginHost, ViewId,
    ViewInfo, codes,
};
use serde_json::Value;

#[derive(Debug, Default)]
pub struct FakeHost {
    /// CDP answers by method; an unknown method answers `plugins.error.not_available`.
    pub cdp: BTreeMap<String, Result<Value, Failure>>,
    /// One-time CDP answers by method, used up in order before [`FakeHost::cdp`] answers.
    pub queued: BTreeMap<String, VecDeque<Result<Value, Failure>>>,
    /// Every CDP command, as `(view, method, params)`.
    pub cdp_sent: Vec<(ViewId, String, Value)>,
    /// What `evaluate` answers, by view (JSON text); an unknown view answers not found.
    pub evaluate: BTreeMap<ViewId, String>,
    pub evaluated: Vec<(ViewId, String)>,
    pub views: Vec<ViewInfo>,
    /// Settings as JSON text by property name.
    pub settings: BTreeMap<String, String>,
    /// Every log line, as `(level, message)`.
    pub logged: Vec<(String, String)>,
    /// The plugin's out folder by file name, read back below `.rbrowser/out/color-picker/`;
    /// `None` (the default) is no project: both refused.
    pub out: Option<BTreeMap<String, Vec<u8>>>,
}

impl FakeHost {
    pub fn answer(&mut self, method: &str, value: Value) -> &mut Self {
        self.cdp.insert(method.to_owned(), Ok(value));
        self
    }

    pub fn view(&mut self, id: ViewId, engine: &str) -> &mut Self {
        self.views.push(ViewInfo {
            id,
            label: format!("View {id}"),
            breakpoint: "bp".to_owned(),
            engine: engine.to_owned(),
            width: 800,
            height: 600,
            dpr: 1.0,
            url: "http://localhost/".to_owned(),
            title: String::new(),
        });
        self
    }
}

/// Where `project_read` finds the out folder.
const OUT_DIR: &str = ".rbrowser/out/color-picker/";

impl FakeHost {
    /// The host with a project and an empty out folder.
    #[must_use]
    pub fn with_project() -> Self {
        Self {
            out: Some(BTreeMap::new()),
            ..Self::default()
        }
    }
}

impl PluginHost for FakeHost {
    fn log(&mut self, level: &str, message: &str) {
        self.logged.push((level.to_owned(), message.to_owned()));
    }

    fn now_unix_seconds(&mut self) -> u64 {
        0
    }

    fn setting(&mut self, key: &str) -> Option<String> {
        self.settings.get(key).cloned()
    }

    fn views(&mut self) -> Result<Vec<ViewInfo>, Failure> {
        Ok(self.views.clone())
    }

    fn active_view(&mut self) -> Result<Option<ViewId>, Failure> {
        Ok(self.views.first().map(|view| view.id))
    }

    fn evaluate(&mut self, view: ViewId, script: &str) -> Result<String, Failure> {
        self.evaluated.push((view, script.to_owned()));
        self.evaluate
            .get(&view)
            .cloned()
            .ok_or_else(|| Failure::coded(FailureKind::NotFound, codes::NOT_FOUND))
    }

    fn cdp_send(&mut self, view: ViewId, method: &str, params: &str) -> Result<String, Failure> {
        let params = serde_json::from_str(params).expect("CDP parameters are JSON");
        self.cdp_sent.push((view, method.to_owned(), params));
        if let Some(answer) = self.queued.get_mut(method).and_then(VecDeque::pop_front) {
            return answer.map(|value| value.to_string());
        }
        match self.cdp.get(method) {
            Some(Ok(value)) => Ok(value.to_string()),
            Some(Err(failure)) => Err(failure.clone()),
            None => Err(Failure::coded(FailureKind::Other, codes::NOT_AVAILABLE)),
        }
    }

    fn fetch(&mut self, _request: &HttpRequest) -> Result<HttpResponse, Failure> {
        Err(Capability::Http.denied())
    }

    fn project_read(&mut self, path: &str) -> Result<Vec<u8>, Failure> {
        let out = self
            .out
            .as_ref()
            .ok_or_else(|| Capability::ProjectRead.denied())?;
        path.strip_prefix(OUT_DIR)
            .and_then(|name| out.get(name))
            .cloned()
            .ok_or_else(|| Failure::coded(FailureKind::NotFound, codes::NOT_FOUND))
    }

    fn project_list(&mut self, _dir: &str) -> Result<Vec<String>, Failure> {
        Err(Capability::ProjectRead.denied())
    }

    fn out_write(&mut self, path: &str, bytes: &[u8]) -> Result<(), Failure> {
        let out = self
            .out
            .as_mut()
            .ok_or_else(|| Capability::OutWrite.denied())?;
        out.insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }

    fn report_findings(&mut self, _items: &[Finding]) -> Result<(), Failure> {
        Err(Capability::Findings.denied())
    }

    fn sidecar_call(&mut self, _method: &str, _params: &str) -> Result<String, Failure> {
        Err(Capability::Sidecar.denied())
    }
}
