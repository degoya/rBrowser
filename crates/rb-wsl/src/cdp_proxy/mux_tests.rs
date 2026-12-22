use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader, DuplexStream};

use super::*;

/// A give-up deadline.
const LIMIT: Duration = Duration::from_secs(60);

/// An echo server on 127.0.0.1; its address.
async fn echo_server() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("binds");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let (mut read, mut write) = stream.into_split();
                let _ = tokio::io::copy(&mut read, &mut write).await;
            });
        }
    });
    address
}

/// A server that answers every connection with `bye` and closes it.
async fn bye_server() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("binds");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let _ = stream.write_all(b"bye").await;
            let _ = stream.shutdown().await;
        }
    });
    address
}

fn halves(
    end: DuplexStream,
) -> (
    BufReader<tokio::io::ReadHalf<DuplexStream>>,
    tokio::io::WriteHalf<DuplexStream>,
) {
    let (read, write) = tokio::io::split(end);
    (BufReader::new(read), write)
}

/// Both ends of a tunnel in this process, the app's toward `proxy`; the helper's port.
async fn tunnel(proxy: SocketAddr) -> u16 {
    let (helper_end, app_end) = tokio::io::duplex(1 << 20);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("binds");
    let port = listener.local_addr().expect("address").port();
    let (input, output) = halves(helper_end);
    tokio::spawn(run(input, output, Side::Helper(listener)));
    let (input, output) = halves(app_end);
    tokio::spawn(run(input, output, Side::App(proxy)));
    port
}

async fn round_trip(port: u16, payload: &[u8]) -> Vec<u8> {
    let mut client = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connects");
    client.write_all(payload).await.expect("writes");
    let mut back = vec![0u8; payload.len()];
    tokio::time::timeout(LIMIT, client.read_exact(&mut back))
        .await
        .expect("in time")
        .expect("reads");
    back
}

#[tokio::test]
async fn bytes_cross_the_tunnel_both_ways() {
    let port = tunnel(echo_server().await).await;
    assert_eq!(
        round_trip(port, b"GET /json/version HTTP/1.1\r\n\r\n").await,
        b"GET /json/version HTTP/1.1\r\n\r\n"
    );
}

#[tokio::test]
async fn several_connections_share_the_tunnel_without_mixing() {
    let port = tunnel(echo_server().await).await;
    let big: Vec<u8> = (0..200_000u32).map(|n| (n % 251) as u8).collect();
    let small = b"small".to_vec();
    let (one, two, three) = tokio::join!(
        round_trip(port, &big),
        round_trip(port, &small),
        round_trip(port, b"third")
    );
    assert_eq!(one, big);
    assert_eq!(two, small);
    assert_eq!(three, b"third");
}

#[tokio::test]
async fn a_closed_proxy_connection_closes_the_client_after_its_bytes() {
    let port = tunnel(bye_server().await).await;
    let mut client = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connects");
    let mut answer = Vec::new();
    tokio::time::timeout(LIMIT, client.read_to_end(&mut answer))
        .await
        .expect("in time")
        .expect("reads");
    assert_eq!(answer, b"bye");
}

#[tokio::test]
async fn an_unreachable_proxy_closes_the_client() {
    let closed = {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("binds");
        listener.local_addr().expect("address")
    };
    let port = tunnel(closed).await;
    let mut client = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connects");
    let mut answer = Vec::new();
    let read = tokio::time::timeout(LIMIT, client.read_to_end(&mut answer))
        .await
        .expect("in time");
    assert!(read.is_err() || answer.is_empty());
}

/// The app end fed by hand: its frames out as lines.
async fn app_by_hand(lines: &str) -> (io::Result<Ended>, String) {
    app_toward(echo_server().await, lines).await
}

/// [`app_by_hand`] with the proxy at `proxy`.
async fn app_toward(proxy: SocketAddr, lines: &str) -> (io::Result<Ended>, String) {
    let (ours, theirs) = tokio::io::duplex(1 << 16);
    let (input, output) = halves(theirs);
    let running = tokio::spawn(run(input, output, Side::App(proxy)));
    let (mut read, mut write) = tokio::io::split(ours);
    write.write_all(lines.as_bytes()).await.expect("writes");
    let ended = tokio::time::timeout(LIMIT, running)
        .await
        .expect("in time")
        .expect("joins");
    drop(write);
    let mut written = String::new();
    let _ = tokio::time::timeout(LIMIT, read.read_to_string(&mut written)).await;
    (ended, written)
}

#[tokio::test]
async fn ping_is_answered_bad_lines_are_named_and_shutdown_ends() {
    let (ended, written) =
        app_by_hand("{\"type\":\"ping\"}\nnonsense\n{\"type\":\"shutdown\"}\n").await;
    assert_eq!(ended.expect("ends"), Ended::Shutdown);
    assert!(written.contains("{\"type\":\"pong\"}"), "{written}");
    assert!(written.contains("{\"type\":\"error\""), "{written}");
}

#[tokio::test]
async fn data_for_an_unknown_connection_is_answered_with_close() {
    let line = format!(
        "{}{}",
        crate::cdp_proxy::frame::encode(&Frame::data(9, b"x")),
        crate::cdp_proxy::frame::encode(&Frame::Shutdown)
    );
    let (_, written) = app_by_hand(&line).await;
    assert!(
        written.contains("{\"type\":\"close\",\"id\":9}"),
        "{written}"
    );
}

#[test]
fn ids_skip_those_in_use_and_never_are_zero() {
    let connections = HashMap::new();
    assert_eq!(next_free(&connections, 0), 1);
    assert_eq!(next_free(&connections, u32::MAX), 1);
}

/// RB-100-72: a client that does not read while an answer of 16 MiB arrives gets all of it once
/// it reads again, and another client is served meanwhile.
#[tokio::test]
async fn an_answer_of_16_mib_waits_for_a_client_that_stopped_reading() {
    const ANSWER: usize = 16 * 1024 * 1024;
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("binds");
    let proxy = listener.local_addr().expect("address");
    let (sent, all_sent) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let (mut large, _) = listener.accept().await.expect("the first client");
        let answer: Vec<u8> = (0..ANSWER).map(|n| (n % 251) as u8).collect();
        large.write_all(&answer).await.expect("the tunnel takes it");
        let _ = large.shutdown().await;
        let (mut small, _) = listener.accept().await.expect("the second client");
        let _ = small.write_all(b"small").await;
        let _ = small.shutdown().await;
        let _ = sent.send(());
    });
    let port = tunnel(proxy).await;
    let mut blocked = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connects");
    // The server accepts the second client after it wrote the whole answer to the first.
    let mut other = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connects");
    let mut small = Vec::new();
    tokio::time::timeout(LIMIT, other.read_to_end(&mut small))
        .await
        .expect("in time")
        .expect("reads");
    assert_eq!(small, b"small");
    all_sent.await.expect("the server wrote both answers");
    let mut answer = Vec::new();
    tokio::time::timeout(LIMIT, blocked.read_to_end(&mut answer))
        .await
        .expect("in time")
        .expect("reads");
    assert_eq!(answer.len(), ANSWER);
    assert!(
        answer
            .iter()
            .enumerate()
            .all(|(n, byte)| *byte == (n % 251) as u8)
    );
}

/// RB-100-72: a socket nobody reads ends once more than [`MAX_WAITING`] waits, and the other end
/// is told why before the `close`.
#[tokio::test]
async fn a_client_too_far_behind_is_ended_and_the_reason_is_told() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("binds");
    let proxy = listener.local_addr().expect("address");
    let held = tokio::spawn(async move {
        let stream = listener.accept().await.expect("the connection");
        std::future::pending::<()>().await;
        drop(stream);
    });
    // The limit and more than the kernel's socket buffers take on top.
    let data = encode(&Frame::data(1, &vec![7u8; CHUNK]));
    let mut lines = encode(&Frame::Open { id: 1 });
    for _ in 0..(MAX_WAITING + 24 * 1024 * 1024) / CHUNK {
        lines.push_str(&data);
    }
    lines.push_str(&encode(&Frame::Shutdown));
    let (ended, written) = app_toward(proxy, &lines).await;
    held.abort();
    assert_eq!(ended.expect("ends"), Ended::Shutdown);
    let reason = written.find("reads too slowly").expect("the reason");
    let close = written
        .find("{\"type\":\"close\",\"id\":1}")
        .expect("the close");
    assert!(reason < close, "{written}");
}

/// A listener whose every accept fails at once: a connected socket whose peer is gone.
#[cfg(unix)]
async fn failing_listener() -> TcpListener {
    let real = TcpListener::bind("127.0.0.1:0").await.expect("binds");
    let peer = TcpStream::connect(real.local_addr().expect("address"))
        .await
        .expect("connects");
    let (accepted, _) = real.accept().await.expect("accepts");
    drop(peer);
    let socket: std::os::fd::OwnedFd = accepted.into_std().expect("a std socket").into();
    TcpListener::from_std(socket.into()).expect("registers")
}

/// RB-100-72: an accept that goes on failing is tried again only after the pause, also while
/// frames arrive meanwhile.
#[cfg(unix)]
#[tokio::test]
async fn a_failing_accept_is_retried_only_after_the_pause() {
    let listener = failing_listener().await;
    let (ours, theirs) = tokio::io::duplex(1 << 16);
    let (input, output) = halves(theirs);
    let started = Instant::now();
    tokio::spawn(run(input, output, Side::Helper(listener)));
    let (input, mut write) = halves(ours);
    let mut lines = input.lines();
    let mut failures = 0;
    while failures < 3 {
        let line = tokio::time::timeout(LIMIT, lines.next_line())
            .await
            .expect("in time")
            .expect("reads")
            .expect("open");
        if line.contains("was not accepted") {
            failures += 1;
            // Each frame drops the pending accept.
            let pings = encode(&Frame::Ping).repeat(10);
            write.write_all(pings.as_bytes()).await.expect("writes");
        }
    }
    assert!(started.elapsed() >= ACCEPT_PAUSE * 2);
}

/// RB-100-72: a closed connection whose client does not read is dropped after the limit, its
/// writer and what waits with it.
#[tokio::test]
async fn a_closed_connection_nobody_reads_is_dropped_after_the_limit() {
    const CHUNKS: usize = 24 * 1024 * 1024 / CHUNK;
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("binds");
    let mut client = TcpStream::connect(listener.local_addr().expect("address"))
        .await
        .expect("connects");
    let (stream, _) = listener.accept().await.expect("accepts");
    let (out, _frames) = mpsc::channel(OUTBOX);
    let (ended, _ids) = mpsc::unbounded_channel();
    let connection = spawn_connection(1, stream, out, ended);
    for _ in 0..CHUNKS {
        assert!(matches!(
            connection.deliver(vec![7u8; CHUNK]),
            Delivery::Taken
        ));
    }
    // The writer holds the other reference: gone when the writer is.
    let waiting = Arc::downgrade(&connection.waiting);
    let mut connections = HashMap::from([(1, connection)]);
    close_local(&mut connections, 1, Duration::from_millis(100));
    assert!(connections.is_empty());
    tokio::time::timeout(LIMIT, async {
        while waiting.strong_count() > 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the writer ends");
    let mut read = Vec::new();
    let _ = tokio::time::timeout(LIMIT, client.read_to_end(&mut read))
        .await
        .expect("the socket is closed");
    assert!(read.len() < CHUNKS * CHUNK, "the rest was dropped");
}
