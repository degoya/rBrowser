//! The NAT tunnel in front of the real proxy (RB-090-06, threat model T13): the helper's side
//! (`serve_cdp_proxy`, its own loopback listener) and the app's side (the handshake, then the
//! multiplex toward the proxy's port) run in this process over a pipe, exactly as `open` wires
//! them through `wsl.exe`. The tunnel carries bytes and opens nothing: a client in WSL without
//! the token gets the proxy's 401 and no socket, as any client on Windows does.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use rb_cdp::ProxyToken;
use rb_wsl::cdp_proxy::app::handshake;
use rb_wsl::cdp_proxy::helper::serve_cdp_proxy;
use rb_wsl::cdp_proxy::mux::{self, Side};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;

use crate::cdp::fake::FakeBrowser;
use crate::cdp_proxy::{Hooks, ProxyServer};

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
/// A give-up deadline, never a bound the test measures.
const LIMIT: Duration = Duration::from_secs(5);

/// The real proxy with the fake browser behind it.
fn proxy() -> (Arc<FakeBrowser>, Arc<ProxyServer>) {
    let (fake, router) = FakeBrowser::connect();
    fake.add_target("V1", "https://a.test/");
    let hooks = Hooks {
        scale: Arc::new(|_: &str| None::<f64>),
        on_end: Arc::new(|_: Vec<String>| {}),
        filter: crate::devtools::hidden::filter(),
    };
    let token = ProxyToken::from_text(TOKEN.to_owned());
    let server =
        ProxyServer::start(&Handle::current(), router, None, token, hooks).expect("listens");
    (fake, server)
}

/// Both ends of the tunnel toward the proxy on `proxy_port`; the helper's port inside "WSL".
async fn tunnel_to(proxy_port: u16) -> u16 {
    let (helper_end, app_end) = tokio::io::duplex(1 << 20);
    let (input, output) = tokio::io::split(helper_end);
    tokio::spawn(serve_cdp_proxy(BufReader::new(input), output, "1.0.0", 0));
    let (read, mut write) = tokio::io::split(app_end);
    let mut read = BufReader::new(read);
    let port = tokio::time::timeout(LIMIT, handshake(&mut read, &mut write))
        .await
        .expect("in time")
        .expect("a port");
    let proxy = SocketAddr::from((Ipv4Addr::LOCALHOST, proxy_port));
    tokio::spawn(mux::run(read, write, Side::App(proxy)));
    port
}

/// `GET path` through the helper's port with `extra` header lines; the status.
async fn get(port: u16, path: &str, extra: &str) -> u16 {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .expect("connects");
    let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{extra}\r\n");
    stream.write_all(request.as_bytes()).await.expect("writes");
    let mut answer = String::new();
    tokio::time::timeout(LIMIT, stream.read_to_string(&mut answer))
        .await
        .expect("in time")
        .expect("reads");
    answer
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .expect("a status")
}

#[tokio::test]
async fn through_the_tunnel_without_the_token_the_proxy_answers_401() {
    let (_fake, server) = proxy();
    let port = tunnel_to(server.port()).await;
    assert_ne!(port, server.port());
    for path in ["/json/version", "/json/list", "/json/protocol"] {
        assert_eq!(get(port, path, "").await, 401, "{path}");
        let wrong = format!("Authorization: Bearer {}\r\n", "f".repeat(64));
        assert_eq!(get(port, path, &wrong).await, 401, "{path}");
    }
    // The control: the same way with the token reaches the proxy's answer.
    let bearer = format!("Authorization: Bearer {TOKEN}\r\n");
    assert_eq!(get(port, "/json/version", &bearer).await, 200);
}

#[tokio::test]
async fn through_the_tunnel_without_the_token_no_browser_socket_opens() {
    let (fake, server) = proxy();
    let port = tunnel_to(server.port()).await;
    let url = format!(
        "ws://127.0.0.1:{port}/devtools/browser/{}",
        server.browser_id()
    );
    let request = url.into_client_request().expect("a request");
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .expect("connects");
    let upgraded = tokio::time::timeout(LIMIT, tokio_tungstenite::client_async(request, stream))
        .await
        .expect("in time");
    assert!(
        upgraded.is_err(),
        "the upgrade went through without a token"
    );
    assert!(fake.sent("Target.attachToBrowserTarget").is_empty());
}
