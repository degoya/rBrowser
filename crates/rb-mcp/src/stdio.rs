//! `rbrowser mcp`: a stdio front end that forwards to the running rBrowser of a project
//! (RB-030-02).
//!
//! [`Locator`] finds the instance through its file and [`instance::probe`]; [`forward`] passes
//! every JSON-RPC line from stdin to the server's `/mcp` with the bearer token and writes the
//! answers back as lines on stdout - nothing else ever reaches stdout. From WSL this is how an
//! agent reaches the Windows app: stdio crosses the interop, where WSL2's NAT would hide
//! Windows' localhost.
//!
//! The bridge never gives up while stdin is open. Without a reachable instance it answers
//! itself ([`offline`]): `initialize` succeeds and every other request gets an error that says
//! what to do (K7). Before a message goes out the instance is probed again when the last probe
//! is older than [`ALIVE_EVERY`] (after a crash whoever took the port over never sees the
//! token); a lost one - the probe fails, the connection is refused, the token is no longer
//! taken - is looked for again and the message goes to the new one, so a restarted rBrowser
//! answers the next call without restarting the client. The server is stateless, so the new
//! instance needs no second `initialize`. A message that may have run (the answer broke off) is
//! never sent twice: it is answered with an error. An answer that cannot be read (too large,
//! cut off) answers its request with an error and the forward goes on.
//!
//! Up to eight requests (`calls::MAX_CALLS`) run at once, so a long one holds up neither the others nor
//! a `ping` (answered here) nor a notification such as `notifications/cancelled` (RB-100-72). The
//! answers come as they are ready, each a whole line; `initialize` is finished before the next
//! line is read. A line that is no JSON, or no UTF-8, gets a JSON-RPC parse error.
//!
//! The server is stateless and cannot notify, so the bridge sends
//! `notifications/tools/list_changed` for it: after the first message that reaches rBrowser
//! once the client was answered offline or the instance was lost (the tools it knows may be
//! none or another instance's), and after an answer whose [`TOOLS_REVISION`] differs from the
//! one of the last `tools/list` (plugin tools came or went). Never after `initialize`, so it
//! never comes before the client said it is initialized.

mod calls;
pub mod locate;
pub mod offline;
mod send;

use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rb_util::{lock, mutex_into_inner};
use serde_json::{Value, json};

use self::calls::{Calls, MAX_CALLS};
pub use self::locate::{Locator, same_root};
use self::send::{Sent, error_for, send};
use crate::instance::{self, Instance};

/// How old the last probe may be before a message goes out.
pub const ALIVE_EVERY: Duration = Duration::from_secs(3);
/// How long one request may take (a navigation waits for its loads).
const REQUEST_TIMEOUT: Duration = Duration::from_secs(600);
/// How long a notification may take: the next line waits for it.
const NOTIFY_TIMEOUT: Duration = Duration::from_secs(10);
/// The most bytes read of one answer.
const MAX_ANSWER: u64 = 64 * 1024 * 1024;

/// Why `rbrowser mcp` cannot reach rBrowser.
#[derive(Debug, thiserror::Error)]
pub enum StdioError {
    /// No live instance for the project (or none at all).
    #[error(
        "no running rBrowser instance for {0}; start it with `rbrowser open --project <dir>` and \
         switch on Settings > Automation > MCP server (Ctrl+Shift+Space , M)"
    )]
    NoInstance(String),
    /// Several live instances and no project to choose.
    #[error("several rBrowser windows run ({0}); pass --project DIR or run inside the project")]
    Several(String),
    /// stdin or stdout failed.
    #[error("stdio: {0}")]
    Io(#[from] std::io::Error),
}

/// The live instance of the project with `key` (the hash of its root) at `project`, or -
/// without a project - the one live instance there is ([`Locator::find`]).
///
/// # Errors
///
/// [`StdioError::NoInstance`] or [`StdioError::Several`].
pub fn find(
    local: &Path,
    key: Option<&str>,
    project: Option<&str>,
) -> Result<Instance, StdioError> {
    Locator::new(local, key, project).find()
}

/// The notification the bridge sends when the client's tool list may be out of date.
const LIST_CHANGED: &str = r#"{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}"#;

/// One line of the client.
struct Message {
    text: String,
    /// The id of a request; `None` for a notification or a batch.
    id: Option<Value>,
    /// Empty for a response or a batch.
    method: String,
    /// The request a `notifications/cancelled` names.
    cancels: Option<Value>,
}

impl Message {
    /// `line` as a message; `None` when it is no JSON.
    fn read(line: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(line).ok()?;
        let method = value["method"].as_str().unwrap_or_default().to_owned();
        let cancels = (method == "notifications/cancelled")
            .then(|| value["params"].get("requestId").cloned())
            .flatten();
        Some(Self {
            id: value.get("id").filter(|id| !id.is_null()).cloned(),
            text: line.to_owned(),
            method,
            cancels,
        })
    }
}

/// The bridge: the reader of stdin and the workers share it.
struct Bridge<L, W> {
    agent: ureq::Agent,
    /// For notifications, which are sent between two reads of stdin ([`NOTIFY_TIMEOUT`]).
    notifier: ureq::Agent,
    link: Mutex<Link<L>>,
    calls: Calls,
    out: Mutex<Out<W>>,
}

/// Where the answers go.
struct Out<W> {
    to: W,
    /// Why nothing more can be written.
    failed: Option<std::io::Error>,
}

/// The connection to rBrowser between messages.
struct Link<L> {
    locate: L,
    current: Option<Instance>,
    /// Counts the instances found: an answer from an older one says nothing about this one.
    found: u64,
    probed: Instant,
    protocol: Option<String>,
    /// Whether an instance was ever reached.
    reached: bool,
    /// Why the last search found none.
    missed: Option<StdioError>,
    /// Whether the client was answered offline since the last instance was reached.
    offline: bool,
    /// The tool revision of the last forwarded `tools/list` (or of the last announcement).
    tools: Option<String>,
    /// Whether `notifications/tools/list_changed` is due.
    announce: bool,
}

/// Forwards the JSON-RPC lines of `input` to the instance `locate` finds - asked again whenever
/// the instance is gone - and its answers to `output`, until `input` ends and the running calls
/// are answered. Blocking.
///
/// # Errors
///
/// stdin or stdout fails; or `input` ended and no instance was ever reached (the last reason
/// none was found, so `rbrowser mcp` ends with its exit code).
pub fn forward<L, W>(locate: L, input: impl BufRead, output: W) -> Result<(), StdioError>
where
    L: FnMut() -> Result<Instance, StdioError> + Send,
    W: Write + Send,
{
    let bridge = Bridge {
        agent: instance::local_agent(Some(REQUEST_TIMEOUT)),
        notifier: instance::local_agent(Some(NOTIFY_TIMEOUT)),
        link: Mutex::new(Link {
            locate,
            current: None,
            found: 0,
            probed: Instant::now(),
            protocol: None,
            reached: false,
            missed: None,
            offline: false,
            tools: None,
            announce: false,
        }),
        calls: Calls::default(),
        out: Mutex::new(Out {
            to: output,
            failed: None,
        }),
    };
    let read = std::thread::scope(|scope| {
        for _ in 0..MAX_CALLS {
            scope.spawn(|| {
                while let Some(call) = bridge.calls.take() {
                    bridge.run(&call, &bridge.agent);
                }
            });
        }
        let read = bridge.read(input);
        bridge.calls.close();
        read
    });
    read?;
    if let Some(error) = mutex_into_inner(bridge.out).failed {
        return Err(error.into());
    }
    let link = mutex_into_inner(bridge.link);
    match link.missed {
        Some(error) if !link.reached => Err(error),
        _ => Ok(()),
    }
}

impl<L, W> Bridge<L, W>
where
    L: FnMut() -> Result<Instance, StdioError>,
    W: Write,
{
    /// Reads `input` to its end. A request goes to the workers, so a long one holds up nothing
    /// after it; `initialize` finishes before the next line is read; a `ping` is answered here
    /// and a notification is sent here, past the calls that run and wait.
    fn read(&self, mut input: impl BufRead) -> std::io::Result<()> {
        let mut line = Vec::new();
        while !self.broken() {
            line.clear();
            if input.read_until(b'\n', &mut line)? == 0 || self.broken() {
                break;
            }
            let text = std::str::from_utf8(&line).map(str::trim);
            if text == Ok("") {
                continue;
            }
            let Some(message) = text.ok().and_then(Message::read) else {
                self.write(&[offline::parse_error()], false);
                continue;
            };
            let method = message.method.as_str();
            if method == "ping"
                && let Some(id) = &message.id
            {
                let pong = json!({ "jsonrpc": "2.0", "id": id, "result": {} });
                self.write(&[pong], false);
            } else if method == "initialize" {
                self.run(&message, &self.agent);
            } else if method.is_empty() || message.id.is_some() {
                self.calls.push(message);
            } else {
                let waited = message
                    .cancels
                    .as_ref()
                    .is_some_and(|id| self.calls.cancel(id));
                // A call that never ran is unknown to rBrowser.
                if !waited {
                    self.run(&message, &self.notifier);
                }
            }
        }
        Ok(())
    }

    /// Whether stdout failed.
    fn broken(&self) -> bool {
        lock(&self.out).failed.is_some()
    }

    /// Forwards `message` and writes what comes back.
    fn run(&self, message: &Message, agent: &ureq::Agent) {
        let answers = self.handle(message, agent);
        let mut link = lock(&self.link);
        let mut announce = false;
        if message.method == "initialize" {
            for answer in &answers {
                if let Some(version) = answer["result"]["protocolVersion"].as_str() {
                    link.protocol = Some(version.to_owned());
                }
            }
        } else {
            announce = std::mem::take(&mut link.announce);
        }
        drop(link);
        self.write(&answers, announce);
    }

    /// Writes `answers` as whole lines, then the announcement when it is due. The first failure
    /// is kept for [`forward`] and nothing is written after it.
    fn write(&self, answers: &[Value], announce: bool) {
        let mut text = String::new();
        for answer in answers {
            text.push_str(&answer.to_string());
            text.push('\n');
        }
        if announce {
            text.push_str(LIST_CHANGED);
            text.push('\n');
        }
        let mut out = lock(&self.out);
        if text.is_empty() || out.failed.is_some() {
            return;
        }
        let mut written = out.to.write_all(text.as_bytes());
        if written.is_ok() {
            written = out.to.flush();
        }
        if let Err(error) = written {
            out.failed = Some(error);
            drop(out);
            self.calls.abandon();
        }
    }

    /// The answers to `message`: from the instance, or - without one - the bridge's own. The
    /// link is locked to find the instance and to note what came back, never while it runs.
    fn handle(&self, message: &Message, agent: &ureq::Agent) -> Vec<Value> {
        let mut lost = String::new();
        for _ in 0..2 {
            let mut link = lock(&self.link);
            let Some(instance) = link.instance() else {
                let why = link
                    .missed
                    .as_ref()
                    .map_or_else(String::new, ToString::to_string);
                link.offline = true;
                return offline::answer(&message.text, &why).into_iter().collect();
            };
            let (protocol, found) = (link.protocol.clone(), link.found);
            drop(link);
            match send(agent, &instance, protocol.as_deref(), message) {
                Sent::Answers(answers, revision) => {
                    lock(&self.link).tools_seen(found, &message.method, revision);
                    return answers;
                }
                Sent::Lost(why) => {
                    tracing::info!(port = instance.port, %why, "the running rBrowser is gone; looking for it again");
                    lock(&self.link).forget(found);
                    lost = why;
                }
                Sent::Broken(why) => {
                    lock(&self.link).forget(found);
                    lost = why;
                    break;
                }
            }
        }
        error_for(message.id.as_ref(), &format!("the running rBrowser {lost}"))
    }
}

impl<L> Link<L>
where
    L: FnMut() -> Result<Instance, StdioError>,
{
    /// Takes the tool `revision` an answer to `method` of the instance number `found` came with:
    /// a `tools/list` is the list the client knows now; any other answer with a different one
    /// makes the announcement due.
    fn tools_seen(&mut self, found: u64, method: &str, revision: Option<String>) {
        if found != self.found {
            return;
        }
        if method == "tools/list" {
            self.announce = false;
            self.tools = revision;
            return;
        }
        if let Some(revision) = revision {
            if self.tools.as_ref().is_some_and(|known| *known != revision) {
                self.announce = true;
            }
            if self.tools.is_some() {
                self.tools = Some(revision);
            }
        }
    }

    /// Drops the instance number `found`, unless another message already found a newer one.
    fn forget(&mut self, found: u64) {
        if found == self.found {
            self.current = None;
        }
    }

    /// The instance to send to: the current one while it answers, else a fresh search.
    fn instance(&mut self) -> Option<Instance> {
        if let Some(current) = &self.current {
            if self.probed.elapsed() < ALIVE_EVERY || instance::probe(current) {
                if self.probed.elapsed() >= ALIVE_EVERY {
                    self.probed = Instant::now();
                }
                return Some(current.clone());
            }
            tracing::info!(
                port = current.port,
                "the running rBrowser no longer answers"
            );
            self.current = None;
        }
        match (self.locate)() {
            Ok(found) => {
                tracing::info!(port = found.port, project = %found.project, "rbrowser mcp reached the running rBrowser");
                // The client knows no tools (answered offline) or another instance's.
                self.announce |= self.reached || self.offline;
                self.offline = false;
                self.tools = None;
                self.current = Some(found.clone());
                self.found += 1;
                self.probed = Instant::now();
                self.reached = true;
                self.missed = None;
                Some(found)
            }
            Err(error) => {
                self.missed = Some(error);
                None
            }
        }
    }
}

/// `rbrowser mcp`: forwards stdin and stdout to the instance `locator` finds.
///
/// # Errors
///
/// As [`forward`].
pub fn run(locator: &Locator) -> Result<(), StdioError> {
    let stdin = std::io::stdin();
    forward(|| locator.find(), stdin.lock(), std::io::stdout())
}

#[cfg(test)]
#[path = "stdio_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "stdio/parallel_tests.rs"]
mod parallel_tests;
