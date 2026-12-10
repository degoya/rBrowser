//! The helpers the app's unit tests share (RB-100-52): the bounded poll [`until`], the core
//! command list [`core_defs`] a module's shortcut lint runs against, the log capture [`Log`],
//! a core on the fake browser ([`ui_and_core`]), the shell's messages, a few small builders and
//! the [`Forwarding`] plugin of the host protocols.
//! Test code only: the module is compiled under `cfg(test)`.

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use rb_commands::keymap::{EVENTFLAG_CONTROL_DOWN, EVENTFLAG_SHIFT_DOWN};
use rb_commands::{CommandDef, CommandError, builtin};
use rb_config::Environment;
use rb_plugin_types::Failure;
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tracing_subscriber::fmt::MakeWriter;

use crate::cdp::fake::FakeBrowser;
use crate::control::{Core, CoreSetup, KeyDown};
use crate::host::Host;
use crate::host::state::default_config;
use crate::host::ui::recording::{RecordingUi, UiCall};
use crate::plugins::runtime::Component;

/// The poll step of every `until`.
const STEP: Duration = Duration::from_millis(5);

/// Waits until `done` holds: 200 polls of 5 ms (a budget of about a second), then panics. A
/// bounded poll, never a fixed sleep. The `until_*` variants differ only in the budget; a test
/// file takes the one it always had, `use crate::test_support::until_2s as until;`.
pub(crate) async fn until(done: impl FnMut() -> bool) {
    poll(200, done).await;
}

/// [`until`] with 400 polls, about two seconds.
pub(crate) async fn until_2s(done: impl FnMut() -> bool) {
    poll(400, done).await;
}

/// [`until`] with 1000 polls, about five seconds.
pub(crate) async fn until_5s(done: impl FnMut() -> bool) {
    poll(1000, done).await;
}

/// [`until`] with 2000 polls, about ten seconds.
pub(crate) async fn until_10s(done: impl FnMut() -> bool) {
    poll(2000, done).await;
}

/// Polls `done` every [`STEP`] at most `tries` times; panics when it never held.
async fn poll(tries: u32, mut done: impl FnMut() -> bool) {
    for _ in 0..tries {
        if done() {
            return;
        }
        tokio::time::sleep(STEP).await;
    }
    panic!("condition not reached");
}

/// One part of the core command list: a module's `definitions`.
pub(crate) type Defs = fn() -> Result<Vec<CommandDef>, CommandError>;

/// `diagnostics.create` as a [`Defs`] part.
pub(crate) fn diag() -> Result<Vec<CommandDef>, CommandError> {
    rb_diag::command_def().map(|def| vec![def])
}

/// The built-in commands and the grid's, then each of `parts` in order: the core commands a
/// module's defaults are linted against.
pub(crate) fn core_defs(parts: &[Defs]) -> Vec<CommandDef> {
    let mut defs = builtin::definitions();
    defs.extend(crate::commands::definitions().expect("the grid's definitions"));
    for part in parts {
        defs.extend(part().expect("a module's definitions"));
    }
    defs
}

/// A log: every line any thread writes, for `with_writer` of a `tracing_subscriber`.
#[derive(Clone, Default)]
pub(crate) struct Log(Arc<Mutex<Vec<u8>>>);

impl Log {
    /// What was written so far.
    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&rb_util::lock(&self.0)).into_owned()
    }

    /// A subscriber at DEBUG into this log, for `tracing::subscriber::set_default`.
    pub(crate) fn subscriber(&self) -> impl tracing::Subscriber + Send + Sync + use<> {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_ansi(false)
            .with_writer(self.clone())
            .finish()
    }
}

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        rb_util::lock(&self.0).extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Log {
    type Writer = Log;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// A core on the fake browser with the default config's three views, and the recording UI.
pub(crate) fn ui_and_core() -> (Arc<RecordingUi>, Arc<Core>) {
    let (_fake, router) = FakeBrowser::connect();
    let ui = Arc::new(RecordingUi::default());
    let host = Host::new(ui.clone(), router, Handle::current());
    host.open_config(default_config(), None).expect("opens");
    let core = Core::new(host, ui.clone(), Handle::current(), CoreSetup::default());
    (ui, core)
}

/// [`ui_and_core`] without the UI.
pub(crate) fn core() -> Arc<Core> {
    ui_and_core().1
}

/// The messages sent to the shell, as JSON.
pub(crate) fn shell_messages(ui: &RecordingUi) -> Vec<Value> {
    ui.calls()
        .into_iter()
        .filter_map(|call| match call {
            UiCall::Shell(script) => {
                let start = script.find("detail:")? + "detail:".len();
                let end = script.rfind("}));")?;
                serde_json::from_str(&script[start..end]).ok()
            }
            _ => None,
        })
        .collect()
}

/// The leader chord's key, `Ctrl+Shift+Space`.
pub(crate) fn leader() -> KeyDown {
    KeyDown {
        flags: EVENTFLAG_CONTROL_DOWN | EVENTFLAG_SHIFT_DOWN,
        windows_key_code: 0x20,
        character: Some(' '),
        unmodified_character: Some(' '),
    }
}

/// An environment with only an id and a URL.
pub(crate) fn environment(id: &str, url: &str) -> Environment {
    Environment {
        id: id.to_owned(),
        url: url.to_owned(),
        color: None,
        reload_interval_sec: None,
        asset_origins: Vec::new(),
    }
}

/// Drops every `null` member of `value`, at every depth.
pub(crate) fn without_nulls(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|_, item| !item.is_null());
            map.values_mut().for_each(without_nulls);
        }
        Value::Array(items) => items.iter_mut().for_each(without_nulls),
        _ => {}
    }
}

/// A plugin that forwards to a host protocol (the API client's, the load test's): it asks with
/// `offer` for its `op` argument while it has no `result`, then answers the result; `greedy` asks
/// again on the second call.
pub(crate) struct Forwarding {
    offer: &'static str,
    result: &'static str,
    greedy: bool,
    calls: Mutex<Vec<Value>>,
}

impl Forwarding {
    pub(crate) fn new(offer: &'static str, result: &'static str, greedy: bool) -> Self {
        Self {
            offer,
            result,
            greedy,
            calls: Mutex::new(Vec::new()),
        }
    }

    /// The arguments of every call so far.
    pub(crate) fn calls(&self) -> Vec<Value> {
        rb_util::lock(&self.calls).clone()
    }

    fn answer(&self, args: &str) -> Result<String, Failure> {
        let args: Value = serde_json::from_str(args).expect("json args");
        rb_util::lock(&self.calls).push(args.clone());
        if let Some(result) = args.get(self.result)
            && !self.greedy
        {
            return Ok(json!({ "result": result }).to_string());
        }
        if args.get(self.offer).is_some() || self.greedy {
            let mut asked = serde_json::Map::new();
            asked.insert(self.offer.to_owned(), args["op"].clone());
            return Ok(Value::Object(asked).to_string());
        }
        Ok(json!({ "plain": true }).to_string())
    }
}

#[async_trait]
impl Component for Forwarding {
    async fn page_message(&self, _view: u32, _message: &Value) -> Result<String, Failure> {
        Ok("{}".to_owned())
    }

    async fn run_command(&self, _command: &str, args: &str) -> Result<String, Failure> {
        self.answer(args)
    }

    async fn call_tool(&self, _tool: &str, args: &str) -> Result<String, Failure> {
        self.answer(args)
    }
}
