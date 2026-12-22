//! One message to the running rBrowser over HTTP and what comes back ([`Sent`]), read into the
//! lines the bridge writes: a JSON answer, a server-sent event stream or the error that answers
//! the request when neither can be read.

use serde_json::{Value, json};

use super::{MAX_ANSWER, Message};
use crate::http::TOOLS_REVISION;
use crate::instance::Instance;

/// What sending one message came to.
pub(super) enum Sent {
    /// The answers to write (none for a notification) and the tool revision they came with.
    Answers(Vec<Value>, Option<String>),
    /// The instance is gone and the message never ran there: look again and send it again.
    Lost(String),
    /// No answer came, but it may have run: answered with an error, not sent again.
    Broken(String),
}

/// Sends `message` to `instance`, in the MCP version `protocol` once it is agreed.
pub(super) fn send(
    agent: &ureq::Agent,
    instance: &Instance,
    protocol: Option<&str>,
    message: &Message,
) -> Sent {
    let id = message.id.as_ref();
    let bearer = format!("Bearer {}", instance.token);
    let mut request = agent
        .post(instance.mcp_url())
        .header("Authorization", &bearer)
        .header("Accept", "application/json, text/event-stream")
        .content_type("application/json");
    if let Some(version) = protocol {
        request = request.header("MCP-Protocol-Version", version);
    }
    let mut response = match request.send(message.text.as_str()) {
        Ok(response) => response,
        // Nothing reached a server: safe to send again.
        Err(ureq::Error::ConnectionFailed) => {
            return Sent::Lost("refused the connection".to_owned());
        }
        Err(ureq::Error::Io(error)) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
            return Sent::Lost("refused the connection".to_owned());
        }
        // It may have run: answered, not sent again; the next message looks again.
        Err(error) => return Sent::Broken(format!("did not answer ({error})")),
    };
    let status = response.status().as_u16();
    if status == 401 {
        // Another instance took the port, or the token changed: it never ran.
        return Sent::Lost("no longer takes this token".to_owned());
    }
    let revision = response
        .headers()
        .get(TOOLS_REVISION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    if status == 202 {
        return Sent::Answers(Vec::new(), revision);
    }
    let event_stream = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/event-stream"));
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_ANSWER)
        .read_to_string()
        .map_err(|error| error.to_string());
    if !(200..300).contains(&status) {
        return Sent::Answers(
            error_for(
                id,
                &format!("the running rBrowser refused the message (HTTP {status})"),
            ),
            None,
        );
    }
    Sent::Answers(answers_of(body, event_stream, id), revision)
}

/// The messages to write for one answer `body` (a server-sent event stream or one JSON
/// message): every one that parses. When none does - the body could not be read (larger than
/// [`MAX_ANSWER`], cut off) or holds no JSON - the request `id`, when it is one, gets a
/// JSON-RPC error instead of silence; the bridge goes on with the next line.
pub(super) fn answers_of(
    body: Result<String, String>,
    event_stream: bool,
    id: Option<&Value>,
) -> Vec<Value> {
    let parsed: Vec<Value> = match &body {
        Ok(body) if event_stream => sse_data(body)
            .iter()
            .filter_map(|answer| serde_json::from_str(answer).ok())
            .collect(),
        Ok(body) => serde_json::from_str(body).ok().into_iter().collect(),
        Err(_) => Vec::new(),
    };
    if !parsed.is_empty() {
        return parsed;
    }
    let why = match body {
        Err(error) => format!("the answer of the running rBrowser could not be read ({error})"),
        Ok(_) => {
            "the answer of the running rBrowser could not be read (no JSON-RPC message)".to_owned()
        }
    };
    error_for(id, &why)
}

/// A JSON-RPC error answering the request `id`; nothing for a notification.
pub(super) fn error_for(id: Option<&Value>, why: &str) -> Vec<Value> {
    id.map(|id| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32603, "message": why },
        })
    })
    .into_iter()
    .collect()
}

/// The `data:` payloads of a server-sent event stream, one per event.
pub(super) fn sse_data(body: &str) -> Vec<String> {
    let mut events = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in body.lines().chain(std::iter::once("")) {
        if line.is_empty() {
            if !current.is_empty() {
                events.push(current.join("\n"));
                current.clear();
            }
        } else if let Some(data) = line.strip_prefix("data:") {
            current.push(data.strip_prefix(' ').unwrap_or(data));
        }
    }
    events
}
