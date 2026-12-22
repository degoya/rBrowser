//! Both ends of the tunnel's multiplex. The helper ([`Side::Helper`]) accepts connections on its
//! listener and announces each with `open`; the app ([`Side::App`]) answers an `open` with a
//! connection to its proxy (or `close` when that fails). From then on both ends pump bytes as
//! `data` frames and end a connection with `close` when their local socket ends. A line reader
//! task, a line writer task and one reader and one writer task per connection keep the main
//! loop free of partial reads; per connection at most [`MAX_WAITING`] bytes wait for a slow
//! socket, more ends that connection rather than the memory. There is no back pressure across the
//! tunnel: one pipe carries every connection, a stalled one would hold up the others. What ends a
//! connection early is also told to the other end as an `error` frame - the helper has no log of
//! its own (RB-100-72).

use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::frame::{CHUNK, Frame, decode, encode, payload};
use crate::protocol::MAX_LINE;

/// The most connections at once; more are refused.
pub const MAX_CONNECTIONS: usize = 64;
/// The bytes that may wait for one slow socket: room for a large screenshot's answer.
pub const MAX_WAITING: usize = 32 * 1024 * 1024;
/// What a waiting chunk counts beside its bytes, so many tiny ones are bounded too.
const CHUNK_COST: usize = 64;
/// How long the listener rests after a failed accept, which may go on failing (no handles left).
const ACCEPT_PAUSE: Duration = Duration::from_millis(200);
/// How long a closed connection's client may take to read what still waits for it. Its bytes no
/// longer count against [`MAX_CONNECTIONS`], so they must not wait for ever.
const DRAIN_LIMIT: Duration = Duration::from_secs(30);
/// The frames that may wait for the stdio writer.
const OUTBOX: usize = 256;

/// Which end of the tunnel this is.
#[derive(Debug)]
pub enum Side {
    /// The helper in WSL: accepts on the listener.
    Helper(TcpListener),
    /// The app on Windows: connects to its proxy at the address.
    App(SocketAddr),
}

/// How a multiplex ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The other end sent `shutdown`.
    Shutdown,
    /// The other end closed its output.
    Closed,
}

struct Connection {
    to_socket: mpsc::UnboundedSender<Vec<u8>>,
    /// The [`cost`] of the chunks the writer has not written yet.
    waiting: Arc<AtomicUsize>,
    reader: JoinHandle<()>,
    writer: JoinHandle<()>,
}

/// What became of a chunk for a connection's socket.
enum Delivery {
    /// It waits for the writer.
    Taken,
    /// The connection is gone.
    Gone,
    /// More than [`MAX_WAITING`] would wait.
    Behind,
}

impl Connection {
    fn deliver(&self, bytes: Vec<u8>) -> Delivery {
        let cost = cost(&bytes);
        if self.waiting.fetch_add(cost, Ordering::Relaxed) + cost > MAX_WAITING {
            return Delivery::Behind;
        }
        match self.to_socket.send(bytes) {
            Ok(()) => Delivery::Taken,
            Err(_) => Delivery::Gone,
        }
    }
}

/// What `bytes` count while they wait.
fn cost(bytes: &[u8]) -> usize {
    bytes.len() + CHUNK_COST
}

/// Runs the multiplex of `side` with the other end's frames on `input` and ours to `output`,
/// until the other end ends it.
///
/// # Errors
///
/// When reading `input` fails or a line is longer than the protocol allows.
pub async fn run<R, W>(input: R, output: W, side: Side) -> io::Result<Ended>
where
    R: AsyncBufRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let (out, out_rx) = mpsc::channel::<Frame>(OUTBOX);
    let writer = tokio::spawn(write_frames(output, out_rx));
    let (lines, mut incoming) = mpsc::channel::<io::Result<String>>(OUTBOX);
    let line_reader = tokio::spawn(read_lines(input, lines));
    let (ended_tx, mut ended) = mpsc::unbounded_channel::<u32>();
    let (listener, proxy) = match side {
        Side::Helper(listener) => (Some(listener), None),
        Side::App(proxy) => (None, Some(proxy)),
    };
    let mut connections: HashMap<u32, Connection> = HashMap::new();
    let mut next_id: u32 = 0;
    let mut accept_after = Instant::now();
    let result = loop {
        tokio::select! {
            accepted = accept(listener.as_ref(), accept_after) => {
                let stream = match accepted {
                    Ok(stream) => stream,
                    Err(error) => {
                        accept_after = Instant::now() + ACCEPT_PAUSE;
                        report(&out, format!("a connection was not accepted: {error}")).await;
                        continue;
                    }
                };
                if connections.len() >= MAX_CONNECTIONS {
                    tracing::warn!("the CDP tunnel refused a connection: too many open");
                    continue;
                }
                next_id = next_free(&connections, next_id);
                let _ = out.send(Frame::Open { id: next_id }).await;
                let connection = spawn_connection(next_id, stream, out.clone(), ended_tx.clone());
                connections.insert(next_id, connection);
            }
            line = incoming.recv() => {
                let frame = match line {
                    None => break Ok(Ended::Closed),
                    Some(Err(error)) => break Err(error),
                    Some(Ok(line)) => match decode(&line) {
                        Ok(frame) => frame,
                        Err(error) => {
                            let _ = out.send(Frame::Error { message: error.to_string() }).await;
                            continue;
                        }
                    },
                };
                match frame {
                    Frame::Open { id } => {
                        let opened = match proxy {
                            Some(proxy) if connections.len() < MAX_CONNECTIONS && !connections.contains_key(&id) => {
                                TcpStream::connect(proxy).await.ok()
                            }
                            _ => None,
                        };
                        match opened {
                            Some(stream) => {
                                let connection = spawn_connection(id, stream, out.clone(), ended_tx.clone());
                                connections.insert(id, connection);
                            }
                            None => {
                                let _ = out.send(Frame::Close { id }).await;
                            }
                        }
                    }
                    Frame::Data { id, data } => {
                        let delivery = match (connections.get(&id), payload(&data)) {
                            (Some(connection), Ok(bytes)) => connection.deliver(bytes),
                            _ => Delivery::Gone,
                        };
                        match delivery {
                            Delivery::Taken => continue,
                            Delivery::Gone => close_local(&mut connections, id, DRAIN_LIMIT),
                            Delivery::Behind => {
                                drop_local(&mut connections, id);
                                report(&out, format!(
                                    "connection {id} was ended: its client reads too slowly, over {} MiB waited",
                                    MAX_WAITING / (1024 * 1024)
                                )).await;
                            }
                        }
                        let _ = out.send(Frame::Close { id }).await;
                    }
                    Frame::Close { id } => close_local(&mut connections, id, DRAIN_LIMIT),
                    Frame::Ping => {
                        let _ = out.send(Frame::Pong).await;
                    }
                    Frame::Shutdown => break Ok(Ended::Shutdown),
                    Frame::Pong | Frame::Listening { .. } => {}
                    Frame::Error { message } => {
                        tracing::warn!(%message, "the other end of the CDP tunnel reported a problem");
                    }
                }
            }
            Some(id) = ended.recv() => {
                if connections.contains_key(&id) {
                    close_local(&mut connections, id, DRAIN_LIMIT);
                    let _ = out.send(Frame::Close { id }).await;
                }
            }
        }
    };
    for id in connections.keys().copied().collect::<Vec<_>>() {
        close_local(&mut connections, id, DRAIN_LIMIT);
    }
    line_reader.abort();
    drop(out);
    let _ = writer.await;
    result
}

/// Says `message` in this end's log and, as an `error` frame, in the other end's.
async fn report(out: &mpsc::Sender<Frame>, message: String) {
    tracing::warn!(%message, "the CDP tunnel");
    let _ = out.send(Frame::Error { message }).await;
}

/// The next connection from `listener`, not before `after` (the time the pause after a failure
/// ends, kept by the caller: this future is dropped whenever a frame arrives); never for the app,
/// which has no listener.
async fn accept(listener: Option<&TcpListener>, after: Instant) -> io::Result<TcpStream> {
    match listener {
        Some(listener) => {
            tokio::time::sleep_until(after).await;
            listener.accept().await.map(|(stream, _)| stream)
        }
        None => std::future::pending().await,
    }
}

/// An id after `last` that no open connection has.
fn next_free(connections: &HashMap<u32, Connection>, last: u32) -> u32 {
    let mut id = last.wrapping_add(1).max(1);
    while connections.contains_key(&id) {
        id = id.wrapping_add(1).max(1);
    }
    id
}

/// Ends the local side of `id`: its reader stops, its writer sends what waits and closes, within
/// `limit`; what the client has not read by then is dropped with the socket.
fn close_local(connections: &mut HashMap<u32, Connection>, id: u32, limit: Duration) {
    if let Some(connection) = connections.remove(&id) {
        let Connection {
            to_socket,
            reader,
            mut writer,
            ..
        } = connection;
        reader.abort();
        // The writer ends once the queue is empty and closed.
        drop(to_socket);
        tokio::spawn(async move {
            if tokio::time::timeout(limit, &mut writer).await.is_err() {
                tracing::warn!(
                    id,
                    "a closed CDP tunnel connection was dropped: its client did not read"
                );
                writer.abort();
            }
        });
    }
}

/// Ends the local side of `id` at once: what waits for its socket is dropped with it.
fn drop_local(connections: &mut HashMap<u32, Connection>, id: u32) {
    if let Some(connection) = connections.remove(&id) {
        connection.reader.abort();
        connection.writer.abort();
    }
}

fn spawn_connection(
    id: u32,
    stream: TcpStream,
    out: mpsc::Sender<Frame>,
    ended: mpsc::UnboundedSender<u32>,
) -> Connection {
    let (mut read_half, mut write_half) = stream.into_split();
    // Unbounded in chunks, bounded in bytes by [`Connection::deliver`].
    let (to_socket, mut from_tunnel) = mpsc::unbounded_channel::<Vec<u8>>();
    let waiting = Arc::new(AtomicUsize::new(0));
    let written = waiting.clone();
    let failed = ended.clone();
    let writer = tokio::spawn(async move {
        while let Some(bytes) = from_tunnel.recv().await {
            if write_half.write_all(&bytes).await.is_err() {
                let _ = failed.send(id);
                return;
            }
            written.fetch_sub(cost(&bytes), Ordering::Relaxed);
        }
        let _ = write_half.shutdown().await;
    });
    let reader = tokio::spawn(async move {
        let mut buffer = vec![0u8; CHUNK];
        loop {
            match read_half.read(&mut buffer).await {
                Ok(0) | Err(_) => break,
                Ok(read) => {
                    if out.send(Frame::data(id, &buffer[..read])).await.is_err() {
                        break;
                    }
                }
            }
        }
        let _ = ended.send(id);
    });
    Connection {
        to_socket,
        waiting,
        reader,
        writer,
    }
}

/// Reads lines of at most [`MAX_LINE`] bytes into `lines` until the end or an error.
async fn read_lines<R: AsyncBufRead + Unpin>(
    mut input: R,
    lines: mpsc::Sender<io::Result<String>>,
) {
    loop {
        let mut bytes = Vec::new();
        let limit = u64::try_from(MAX_LINE)
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        let read = (&mut input).take(limit).read_until(b'\n', &mut bytes).await;
        let line = match read {
            Ok(0) => return,
            Ok(_) if bytes.len() > MAX_LINE => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a CDP tunnel line is too long",
            )),
            Ok(_) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(error) => Err(error),
        };
        let failed = line.is_err();
        if lines.send(line).await.is_err() || failed {
            return;
        }
    }
}

async fn write_frames<W: AsyncWrite + Unpin>(mut output: W, mut frames: mpsc::Receiver<Frame>) {
    while let Some(frame) = frames.recv().await {
        if output.write_all(encode(&frame).as_bytes()).await.is_err() {
            return;
        }
        // Flush when nothing else waits, so a burst goes out in one write.
        if frames.is_empty() && output.flush().await.is_err() {
            return;
        }
    }
    let _ = output.flush().await;
}

#[cfg(test)]
#[path = "mux_tests.rs"]
mod tests;
