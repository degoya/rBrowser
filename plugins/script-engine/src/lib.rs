//! rBrowser's script engine (RB-098-01, MCP code mode): one short JavaScript per run on the Boa
//! engine, its only way out the [`Host`] - one MCP tool call at a time and the wall clock.
//!
//! The component (`src/guest.rs`, wasm32 only) exports `rbrowser:script/engine.run` and imports
//! `rbrowser:script/host` (`crates/rb-script/wit/script.wit`) and nothing else: no WASI, so no file
//! system, network, environment or process exists for a script to reach. rBrowser's sandbox
//! (`crates/rb-script`) runs it in wasmtime with a memory limit and an epoch deadline, one
//! instance per run. The logic here is plain Rust and tested natively.
//!
//! A run: a fresh realm, the prelude (`src/prelude.js`: `rb`, `console`), then the script as the
//! body of `async function (args, target)`. `rb.<tool>(input)` queues the call and answers a
//! promise; when the jobs have run to the end, every call queued meanwhile goes to the host as
//! one batch ([`Host::call_batch`], RB-110-21) - so `Promise.all([rb.a(), rb.b()])` runs both
//! at once - and each answer settles its promise; then the jobs run again, until no call is
//! queued. A refusal rejects the promise with an `Error` named `ToolError` carrying `tool` and
//! `code`. A promise that never settles is `script.unsettled`. [`check`] parses a script and
//! runs nothing (a saved script's check, RB-110-21).

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use boa_engine::context::Clock;
use boa_engine::context::time::JsInstant;
use boa_engine::module::IdleModuleLoader;
use boa_engine::property::Attribute;
use boa_engine::{Context, JsResult, JsString, JsValue, Source};

#[cfg(target_arch = "wasm32")]
mod guest;

/// What a script reaches: the MCP tools and the clock.
pub trait Host {
    /// Runs the MCP tool `tool` with `arguments` (JSON text): its answer, or the refusal as JSON
    /// text `{"code", "message"}`.
    ///
    /// # Errors
    ///
    /// The tool's refusal.
    fn call(&mut self, tool: &str, arguments: &str) -> Result<String, String>;

    /// Runs `calls` (tool, arguments) and answers each as [`Host::call`] does, in the order of
    /// `calls` (RB-110-21); the component's host runs them at once. One after the other by
    /// default.
    fn call_batch(&mut self, calls: &[(String, String)]) -> Vec<Result<String, String>> {
        calls
            .iter()
            .map(|(tool, arguments)| self.call(tool, arguments))
            .collect()
    }

    /// Milliseconds since the Unix epoch.
    fn clock_ms(&self) -> u64;
}

/// The code of a script that does not parse.
pub const SYNTAX: &str = "script.syntax";
/// The code of a script whose promise never settled.
pub const UNSETTLED: &str = "script.unsettled";
/// The code of a failure of the engine itself.
pub const INTERNAL: &str = "script.internal";

/// The prelude every run starts with.
const PRELUDE: &str = include_str!("prelude.js");
/// What comes before the script: its first line is the source's second.
const WRAPPER_HEAD: &str = "__rb_start(async function (args, target) {\n";
/// What comes after the script.
const WRAPPER_TAIL: &str = "\n});\n";

thread_local! {
    /// The host of the run going on; one run at a time per thread (the component has one).
    static HOST: RefCell<Option<Box<dyn Host>>> = RefCell::new(None);
}

/// Runs `code` with `args` and `target` (JSON texts). Ok: `{"value", "logs"}` as JSON text. Err:
/// `{"code", "name", "message", "line"?, "tool"?, "logs"?}` as JSON text.
///
/// # Errors
///
/// The script does not parse (`script.syntax`), threw (`script.error` or the tool's code),
/// never settled (`script.unsettled`), or the engine failed (`script.internal`).
pub fn run(code: &str, args: &str, target: &str, host: Box<dyn Host>) -> Result<String, String> {
    HOST.with(|slot| *slot.borrow_mut() = Some(host));
    let answer = run_in_realm(code, args, target);
    HOST.with(|slot| *slot.borrow_mut() = None);
    answer
}

/// Parses `code` as [`run`] wraps it and runs nothing: no host is reached (RB-110-21).
///
/// # Errors
///
/// The failure JSON of [`run`]: `script.syntax` with the line, or `script.internal`.
pub fn check(code: &str) -> Result<(), String> {
    let mut context = realm()?;
    let source = format!("{WRAPPER_HEAD}{code}{WRAPPER_TAIL}");
    let parsed = Source::from_bytes(source.as_bytes()).with_path(Path::new("script"));
    boa_engine::script::Script::parse(parsed, None, &mut context)
        .map(|_| ())
        .map_err(|error| syntax_failure(&error.to_string()))
}

/// A fresh context: the host's clock, no module loader.
fn realm() -> Result<Context, String> {
    Context::builder()
        .clock(Rc::new(HostClock::default()))
        // No module is ever loaded: `import()` is refused, and no file is read.
        .module_loader(Rc::new(IdleModuleLoader))
        .build()
        .map_err(|error| failure(INTERNAL, "Error", &error.to_string(), None))
}

/// The failure of a script that does not parse, from the parser's `message`.
fn syntax_failure(message: &str) -> String {
    failure(SYNTAX, "SyntaxError", message, syntax_line(message))
}

fn internal(error: &impl std::fmt::Display) -> String {
    failure(INTERNAL, "Error", &error.to_string(), None)
}

fn run_in_realm(code: &str, args: &str, target: &str) -> Result<String, String> {
    let mut context = realm()?;
    prepare(&mut context, args, target).map_err(|error| internal(&error))?;
    let source = format!("{WRAPPER_HEAD}{code}{WRAPPER_TAIL}");
    let parsed = Source::from_bytes(source.as_bytes()).with_path(Path::new("script"));
    if let Err(error) = context.eval(parsed) {
        return Err(syntax_failure(&error.to_string()));
    }
    // RB-110-21: the jobs run until they wait for tool calls only; the calls queued meanwhile
    // go to the host as one batch, their answers settle the promises, and the jobs run again.
    loop {
        context.run_jobs().map_err(|error| internal(&error))?;
        let calls = queued(&mut context)?;
        if calls.is_empty() {
            break;
        }
        let answers = HOST.with(|slot| {
            slot.borrow_mut()
                .as_mut()
                .map(|host| host.call_batch(&calls))
        });
        let Some(answers) = answers else {
            return Err(failure(INTERNAL, "Error", "no host for this run", None));
        };
        settle(&mut context, &answers)?;
    }
    let outcome = context
        .eval(Source::from_bytes("__rb_outcome()"))
        .map_err(|error| internal(&error))?;
    if outcome.is_undefined() {
        return Err(failure(
            UNSETTLED,
            "Error",
            "the script awaited a promise that never settles",
            None,
        ));
    }
    let text = outcome
        .to_string(&mut context)
        .map_err(|error| internal(&error))?
        .to_std_string_lossy();
    match text.split_at_checked(1) {
        Some(("1", rest)) => Ok(rest.to_owned()),
        Some(("0", rest)) => Err(rest.to_owned()),
        _ => Err(failure(INTERNAL, "Error", "the run left no outcome", None)),
    }
}

/// The calls the script queued since the last batch (`__rb_take()`), as (tool, arguments).
fn queued(context: &mut Context) -> Result<Vec<(String, String)>, String> {
    let taken = context
        .eval(Source::from_bytes("__rb_take()"))
        .map_err(|error| internal(&error))?;
    let text = taken
        .to_string(context)
        .map_err(|error| internal(&error))?
        .to_std_string_lossy();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(&text).map_err(|error| internal(&error))
}

/// Settles the promises of the last batch with `answers`, in its order (`__rb_settle`): each
/// `"1" + answer` or `"0" + refusal`, as one JSON array of strings.
fn settle(context: &mut Context, answers: &[Result<String, String>]) -> Result<(), String> {
    let flagged: Vec<String> = answers
        .iter()
        .map(|answer| match answer {
            Ok(answer) => format!("1{answer}"),
            Err(refusal) => format!("0{refusal}"),
        })
        .collect();
    let text = serde_json::to_string(&flagged).map_err(|error| internal(&error))?;
    let settle = context
        .global_object()
        .get(JsString::from("__rb_settle"), context)
        .map_err(|error| internal(&error))?;
    let settle = settle
        .as_callable()
        .ok_or_else(|| failure(INTERNAL, "Error", "the prelude has no __rb_settle", None))?;
    settle
        .call(
            &JsValue::undefined(),
            &[JsString::from(text.as_str()).into()],
            context,
        )
        .map(|_| ())
        .map_err(|error| internal(&error))
}

/// The natives and inputs the prelude takes, then the prelude.
fn prepare(context: &mut Context, args: &str, target: &str) -> JsResult<()> {
    let removable = Attribute::WRITABLE | Attribute::CONFIGURABLE;
    context.register_global_property(
        JsString::from("__rb_args"),
        JsString::from(args),
        removable,
    )?;
    context.register_global_property(
        JsString::from("__rb_target"),
        JsString::from(target),
        removable,
    )?;
    context.eval(Source::from_bytes(PRELUDE).with_path(Path::new("rb")))?;
    Ok(())
}

/// The failure JSON the host reads.
fn failure(code: &str, name: &str, message: &str, line: Option<u32>) -> String {
    let mut body = serde_json::json!({ "code": code, "name": name, "message": message });
    if let Some(line) = line {
        body["line"] = serde_json::json!(line);
    }
    body.to_string()
}

/// The script's line of a parse error (`... at line 3, col 5`), the wrapper's line taken off.
fn syntax_line(message: &str) -> Option<u32> {
    let (_, rest) = message.rsplit_once("at line ")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let line: u32 = digits.parse().ok()?;
    line.checked_sub(1).filter(|line| *line > 0)
}

/// The clock of a run: the host's wall clock, never going back for the monotonic half.
#[derive(Default)]
struct HostClock {
    last: std::cell::Cell<u64>,
}

impl HostClock {
    fn now_ms(&self) -> u64 {
        let now = HOST.with(|slot| slot.borrow().as_ref().map_or(0, |host| host.clock_ms()));
        let now = now.max(self.last.get());
        self.last.set(now);
        now
    }
}

impl Clock for HostClock {
    fn now(&self) -> JsInstant {
        let millis = self.now_ms();
        let nanos = u32::try_from((millis % 1000) * 1_000_000).unwrap_or(0);
        JsInstant::new(millis / 1000, nanos)
    }

    fn system_time_millis(&self) -> i64 {
        i64::try_from(self.now_ms()).unwrap_or(i64::MAX)
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
