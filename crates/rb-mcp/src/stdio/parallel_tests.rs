//! Requests that run at once (RB-100-72), against a server that holds every `tools/call` until it
//! is told to answer: a `ping` and a cancellation pass a running call, the number of calls is
//! bounded, a waiting call that is cancelled never runs, and lines never mix.

use std::io::{BufReader, PipeWriter, Read as _, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rb_util::{condvar_wait, lock};
use serde_json::{Value, json};

use super::calls::MAX_CALLS;
use super::{StdioError, forward};
use crate::instance::{FILE_VERSION, Instance};

/// A give-up deadline.
const LIMIT: Duration = Duration::from_secs(30);

/// Polls until `condition` holds.
fn until(what: &str, condition: impl Fn() -> bool) {
    let start = Instant::now();
    while !condition() {
        if start.elapsed() > LIMIT {
            panic!("gave up: {what}");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// An rBrowser that records every message and holds the answers of `tools/call`.
#[derive(Default)]
struct Holding {
    received: Mutex<Vec<Value>>,
    released: Mutex<bool>,
    release: Condvar,
}

impl Holding {
    /// Serves on a port of its own, each connection in a thread.
    fn start() -> (Arc<Self>, u16) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("binds");
        let port = listener.local_addr().expect("address").port();
        let server = Arc::new(Self::default());
        let serving = server.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = serving.clone();
                std::thread::spawn(move || server.answer(stream));
            }
        });
        (server, port)
    }

    fn answer(&self, mut stream: TcpStream) {
        let Some(message) = read_body(&mut stream) else {
            // The probe: whatever comes back is no proof, the instance is found again.
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            return;
        };
        lock(&self.received).push(message.clone());
        if message["method"] == "tools/call" {
            let mut released = lock(&self.released);
            while !*released {
                released = condvar_wait(&self.release, released);
            }
        }
        let answer = if message.get("id").is_some() {
            let body =
                json!({ "jsonrpc": "2.0", "id": message["id"], "result": { "text": "x".repeat(4096) } })
                    .to_string();
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
        } else {
            "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
        };
        let _ = stream.write_all(answer.as_bytes());
    }

    fn release(&self) {
        *lock(&self.released) = true;
        self.release.notify_all();
    }

    /// The ids of the calls that arrived.
    fn calls(&self) -> Vec<u64> {
        lock(&self.received)
            .iter()
            .filter(|message| message["method"] == "tools/call")
            .filter_map(|message| message["id"].as_u64())
            .collect()
    }

    /// The requests the cancellations that arrived name.
    fn cancelled(&self) -> Vec<Value> {
        lock(&self.received)
            .iter()
            .filter(|message| message["method"] == "notifications/cancelled")
            .map(|message| message["params"]["requestId"].clone())
            .collect()
    }
}

/// The JSON body of one POST; `None` for anything else.
fn read_body(stream: &mut TcpStream) -> Option<Value> {
    let _ = stream.set_read_timeout(Some(LIMIT));
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&bytes[..end]).to_ascii_lowercase();
            if !head.starts_with("post") {
                return None;
            }
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .and_then(|value| value.trim().parse::<usize>().ok())?;
            if bytes.len() >= end + 4 + length {
                return serde_json::from_slice(&bytes[end + 4..end + 4 + length]).ok();
            }
        }
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => return None,
            Ok(read) => bytes.extend_from_slice(&buffer[..read]),
        }
    }
}

/// What the bridge wrote; it takes few bytes at a time, so lines written at once would mix.
#[derive(Clone, Default)]
struct Out(Arc<Mutex<Vec<u8>>>);

impl Write for Out {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let taken = bytes.len().min(512);
        lock(&self.0).extend_from_slice(&bytes[..taken]);
        std::thread::yield_now();
        Ok(taken)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Out {
    /// The ids of the whole lines so far, each one JSON-RPC message.
    fn ids(&self) -> Vec<Value> {
        let bytes = lock(&self.0).clone();
        let whole = bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |end| end + 1);
        String::from_utf8(bytes[..whole].to_vec())
            .expect("UTF-8")
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("a whole message per line"))
            .filter(|message| message["method"].is_null())
            .map(|message| message["id"].clone())
            .collect()
    }

    fn answered(&self, id: u64) -> bool {
        self.ids().contains(&json!(id))
    }
}

/// A bridge to `port`: its stdin, what it wrote and its end.
fn bridge(port: u16) -> (PipeWriter, Out, JoinHandle<Result<(), StdioError>>) {
    let (reader, writer) = std::io::pipe().expect("a pipe");
    let out = Out::default();
    let bridge_out = out.clone();
    let running = std::thread::spawn(move || {
        let instance = Instance {
            version: FILE_VERSION,
            pid: 1,
            port,
            token: "0".repeat(64),
            project: "/home/me/site".to_owned(),
        };
        forward(|| Ok(instance.clone()), BufReader::new(reader), bridge_out)
    });
    (writer, out, running)
}

fn call(id: u64) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": "views_list", "arguments": {} } })
}

fn ping(id: u64) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "ping" })
}

fn cancel(id: u64) -> Value {
    json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": id } })
}

#[test]
fn a_ping_and_a_cancellation_pass_a_running_call() {
    let (server, port) = Holding::start();
    let (mut input, out, running) = bridge(port);
    writeln!(input, "{}", call(1)).expect("written");
    until("the call runs", || server.calls() == [1]);
    writeln!(input, "{}\n{}", ping(2), cancel(1)).expect("written");
    until("the ping is answered", || out.answered(2));
    until("the cancellation arrives", || {
        server.cancelled() == [json!(1)]
    });
    assert!(!out.answered(1), "the call still runs");
    // The end of the input waits for the running call.
    drop(input);
    server.release();
    assert!(running.join().expect("no panic").is_ok());
    assert!(out.answered(1));
}

#[test]
fn the_calls_at_once_are_bounded_and_no_line_mixes() {
    let (server, port) = Holding::start();
    let (mut input, out, running) = bridge(port);
    let most = MAX_CALLS as u64;
    let sent = most * 3;
    for id in 1..=sent {
        writeln!(input, "{}", call(id)).expect("written");
    }
    until("the workers are busy", || server.calls().len() == MAX_CALLS);
    // The last call waits: its cancellation takes it out and stays here. The ping behind it is
    // the barrier.
    writeln!(input, "{}\n{}", cancel(sent), ping(1000)).expect("written");
    until("the ping is answered", || out.answered(1000));
    assert_eq!(server.calls().len(), MAX_CALLS, "no more than the bound");
    assert!(server.cancelled().is_empty(), "a call that never ran");
    server.release();
    drop(input);
    assert!(running.join().expect("no panic").is_ok());
    let mut ids: Vec<u64> = out.ids().iter().filter_map(Value::as_u64).collect();
    ids.sort_unstable();
    let expected: Vec<u64> = (1..sent).chain([1000]).collect();
    assert_eq!(ids, expected, "each call but the cancelled one, once");
    assert!(!server.calls().contains(&sent));
}

#[test]
fn a_line_that_is_no_json_or_no_utf_8_gets_an_error_and_the_bridge_goes_on() {
    let (server, port) = Holding::start();
    server.release();
    let mut input = b"\xff\xfe{}\n{ not json\n\n".to_vec();
    input.extend_from_slice(call(7).to_string().as_bytes());
    let (mut writer, out, running) = bridge(port);
    writer.write_all(&input).expect("written");
    drop(writer);
    assert!(running.join().expect("no panic").is_ok());
    assert_eq!(out.ids(), [Value::Null, Value::Null, json!(7)]);
    let text = String::from_utf8(lock(&out.0).clone()).expect("UTF-8");
    assert_eq!(text.matches("-32700").count(), 2, "{text}");
}

/// stdout is gone: the bridge ends with the reason instead of running on unheard.
#[test]
fn a_failed_output_ends_the_bridge() {
    struct Closed;
    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let input = format!("{}\n{}\n", ping(1), ping(2));
    let ended = forward(
        || Err(StdioError::NoInstance("`/a`".to_owned())),
        input.as_bytes(),
        Closed,
    );
    assert!(matches!(ended, Err(StdioError::Io(_))), "{ended:?}");
}
