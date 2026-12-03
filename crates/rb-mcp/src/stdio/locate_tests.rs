use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::json;

use super::{Locator, same_root};
use crate::McpToken;
use crate::instance::{APP, FILE_VERSION, Instance, file_path, probe, write};
use crate::stdio::{StdioError, forward};

fn dead(project: &str) -> Instance {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .port();
    Instance {
        version: FILE_VERSION,
        pid: 1,
        port,
        token: "0".repeat(64),
        project: project.to_owned(),
    }
}

#[test]
fn the_two_share_names_and_both_separators_name_one_root() {
    assert!(same_root(
        r"\\wsl.localhost\Ubuntu\home\me\app",
        r"\\wsl$\Ubuntu\home\me\app\"
    ));
    assert!(same_root(
        r"\\?\UNC\wsl.localhost\Ubuntu\home\me\app",
        "//wsl.localhost/ubuntu/home/me/app"
    ));
    assert!(same_root(r"C:\Sites\App", "c:/sites/app/"));
    assert!(!same_root(r"C:\Sites\App", r"C:\Sites\App2"));
    assert!(!same_root("", r"C:\Sites\App"));
}

#[test]
fn without_a_live_instance_the_message_names_the_project_and_what_to_do() {
    let dir = tempfile::tempdir().expect("temp dir");
    let locator = Locator::new(dir.path(), Some("abc"), Some("/home/me/site"));
    let error = locator.find().expect_err("none");
    assert!(matches!(error, StdioError::NoInstance(_)));
    let text = error.to_string();
    assert!(text.contains("no running rBrowser"), "{text}");
    assert!(text.contains("/home/me/site"), "{text}");
    assert!(text.contains("rbrowser open"), "{text}");
    assert!(
        text.contains("Settings > Automation > MCP server"),
        "{text}"
    );
}

#[test]
fn dead_instance_files_are_ignored_with_and_without_a_project() {
    let dir = tempfile::tempdir().expect("temp dir");
    write(
        &file_path(dir.path(), Some("abc")),
        &dead(r"\\wsl.localhost\Ubuntu\home\me\site"),
    )
    .expect("written");
    write(&file_path(dir.path(), Some("def")), &dead(r"C:\other")).expect("written");
    for locator in [
        Locator::new(dir.path(), Some("abc"), None),
        Locator::new(dir.path(), Some("zzz"), Some(r"\\wsl$\Ubuntu\home\me\site")),
        Locator::new(dir.path(), None, None),
    ] {
        assert!(
            matches!(locator.find(), Err(StdioError::NoInstance(_))),
            "{locator:?}"
        );
    }
}

#[test]
fn the_description_names_the_project_or_any() {
    let dir = tempfile::tempdir().expect("temp dir");
    assert_eq!(
        Locator::new(dir.path(), None, None).describe(),
        "any project"
    );
    assert_eq!(
        Locator::new(dir.path(), Some("k"), Some("/a")).describe(),
        "`/a`"
    );
}

/// The token of the instance file the foreign server does not know.
const TOKEN: &str = "abababababababababababababababababababababababababababababababab";

/// How a server answers `/health?nonce=<nonce>` on `port`.
type Health = Box<dyn Fn(u16, &str) -> String + Send>;

/// `answer` as a [`Health`].
fn health(answer: impl Fn(u16, &str) -> String + Send + 'static) -> Health {
    Box::new(answer)
}

/// Reads one request: its head and the body its `Content-Length` names. The read timeout is a
/// give-up deadline for a client that stops sending.
fn read_request(stream: &mut TcpStream) -> Vec<u8> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => return bytes,
            Ok(read) => bytes.extend_from_slice(&buffer[..read]),
        }
        let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&bytes[..end]).to_ascii_lowercase();
        let length = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length:"))
            .and_then(|value| value.trim().parse::<usize>().ok())
            .unwrap_or(0);
        if bytes.len() >= end + 4 + length {
            return bytes;
        }
    }
}

/// A server on 127.0.0.1 that is not rBrowser: `/health?nonce=<nonce>` gets `answer`'s body,
/// anything else `{}`. Its port and every byte it received.
fn foreign_server(answer: Health) -> (u16, Arc<Mutex<Vec<u8>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("binds");
    let port = listener.local_addr().expect("address").port();
    let received = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&received);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let request = read_request(&mut stream);
            seen.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend_from_slice(&request);
            let head = String::from_utf8_lossy(&request).into_owned();
            let path = head.split(' ').nth(1).unwrap_or_default();
            let body = path
                .strip_prefix("/health?nonce=")
                .map_or_else(|| "{}".to_owned(), |nonce| answer(port, nonce));
            let answer = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    (port, received)
}

fn received_text(received: &Arc<Mutex<Vec<u8>>>) -> String {
    String::from_utf8_lossy(&received.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
}

fn instance_on(port: u16) -> Instance {
    Instance {
        version: FILE_VERSION,
        pid: 1,
        port,
        token: TOKEN.to_owned(),
        project: "/home/me/site".to_owned(),
    }
}

/// The answers a server that does not hold the token can give: a proof under another token, the
/// real proof for another port (passed on from another server) or for another nonce (an old
/// answer), the token itself, no proof, and the right proof under another app name.
fn wrong_answers() -> Vec<(&'static str, Health)> {
    let token = McpToken::from_text(TOKEN);
    let other = McpToken::from_text("cd".repeat(32));
    let (token_a, token_b, token_c) = (token.clone(), token.clone(), token);
    vec![
        (
            "another token",
            health(move |port, nonce| {
                json!({ "app": APP, "proof": other.proof(port, nonce) }).to_string()
            }),
        ),
        (
            "another port",
            health(move |port, nonce| {
                json!({ "app": APP, "proof": token_a.proof(port.wrapping_add(1), nonce) })
                    .to_string()
            }),
        ),
        (
            "another nonce",
            health(move |port, _| {
                json!({ "app": APP, "proof": token_b.proof(port, &"0".repeat(64)) }).to_string()
            }),
        ),
        (
            "the token itself",
            health(|_, _| json!({ "app": APP, "proof": TOKEN }).to_string()),
        ),
        ("no proof", health(|_, _| json!({ "app": APP }).to_string())),
        (
            "another app",
            health(move |port, nonce| {
                json!({ "app": "other", "proof": token_c.proof(port, nonce) }).to_string()
            }),
        ),
    ]
}

/// The control: a server that proves the token passes, so the refusals below are the proof's.
#[test]
fn a_server_with_the_right_proof_passes_the_probe() {
    let token = McpToken::from_text(TOKEN);
    let (port, received) = foreign_server(health(move |port, nonce| {
        json!({ "app": APP, "proof": token.proof(port, nonce) }).to_string()
    }));
    assert!(probe(&instance_on(port)));
    assert!(!received_text(&received).contains(TOKEN));
}

/// A foreign server on the instance file's port with a wrong proof fails the probe, and the
/// probe never sent it the token (RB-090-06).
#[test]
fn a_foreign_server_with_a_wrong_proof_fails_the_probe_and_never_sees_the_token() {
    for (why, answer) in wrong_answers() {
        let (port, received) = foreign_server(answer);
        assert!(!probe(&instance_on(port)), "{why}");
        let text = received_text(&received);
        assert!(text.starts_with("GET /health?nonce="), "{why}: {text}");
        assert!(!text.contains(TOKEN), "{why}: the token reached the server");
    }
}

/// The bridge's whole way in: the instance file names a foreign server's port, the search finds
/// no instance, every message is answered by the bridge itself, and nothing but the probe - no
/// `POST /mcp`, no `Authorization`, no token - reaches that server.
#[test]
fn the_bridge_never_sends_the_token_to_a_server_with_a_wrong_proof() {
    for (why, answer) in wrong_answers() {
        let dir = tempfile::tempdir().expect("temp dir");
        let (port, received) = foreign_server(answer);
        write(&file_path(dir.path(), Some("abc")), &instance_on(port)).expect("written");
        for locator in [
            Locator::new(dir.path(), Some("abc"), None),
            Locator::new(dir.path(), None, Some("/home/me/site")),
            Locator::new(dir.path(), None, None),
        ] {
            assert!(
                matches!(locator.find(), Err(StdioError::NoInstance(_))),
                "{why}: {locator:?}"
            );
        }
        let locator = Locator::new(dir.path(), Some("abc"), None);
        let line = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call",
                           "params": { "name": "navigate", "arguments": {} } })
        .to_string();
        let mut output = Vec::new();
        let ended = forward(|| locator.find(), line.as_bytes(), &mut output);
        assert!(matches!(ended, Err(StdioError::NoInstance(_))), "{why}");
        let answer: serde_json::Value = serde_json::from_slice(&output).expect("one answer");
        assert_eq!(answer["id"], 3, "{why}");
        assert!(answer["error"]["message"].is_string(), "{why}");
        let text = received_text(&received);
        assert!(!text.contains(TOKEN), "{why}: the token reached the server");
        assert!(
            !text.to_ascii_lowercase().contains("authorization"),
            "{why}"
        );
        assert!(
            !text.contains("POST"),
            "{why}: a message reached the server"
        );
    }
}
