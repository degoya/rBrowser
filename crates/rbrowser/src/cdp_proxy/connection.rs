//! One client's WebSocket: a flat session of its own on the pipe, [`rb_cdp::ClientSession`] in
//! between. `/devtools/browser/<id>` attaches a browser session (`Target.attachToBrowserTarget`),
//! `/devtools/page/<targetId>` the page itself - after the filter said the page is visible.
//! Calls go to the pipe in the client's order ([`send_ordered`]) - except a call naming a
//! `targetId`: it asks the browser for that target first, in a task of its own, and is refused
//! when the target is hidden or unknown; a call after it does not wait for that check and may
//! reach the pipe first (the client matches answers by id). When
//! the client leaves, its sessions are detached and the app re-applies the emulation of every
//! view it attached; a rotated token ends the connection at once, also while an answer waits for
//! a client that does not read (RB-100-72). Beside the client's session the
//! connection keeps a browser session of its own that discovers the targets ([`watch`]), so a
//! target the client holds that navigates to a hidden URL is taken from it (RB-090-06).

use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use rb_cdp::proxy::Endpoint;
use rb_cdp::session::Call;
use rb_cdp::target_filter::hides_info;
use rb_cdp::{CallError, ClientSession, FromClient, ToClient};
use rb_engine::EngineError;
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::broadcast::error::{RecvError, TryRecvError};
use tokio::sync::{broadcast, mpsc, watch as watched};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

use super::server::ProxyServer;
use crate::cdp::{CdpEvent, CdpRouter};
use crate::devtools::endpoint::{flush, send_ordered};

type Reply = (Call, Result<Value, EngineError>);

/// How long the close handshake may take with a client that does not read.
const CLOSE_LIMIT: Duration = Duration::from_secs(2);

/// Serves `ws` for `endpoint` until either side ends or `revoked` changes: the token was rotated
/// or the proxy stopped since [`ProxyServer::admit`] judged the request.
pub async fn run<S>(
    ws: WebSocketStream<S>,
    endpoint: Endpoint,
    server: Arc<ProxyServer>,
    mut revoked: watched::Receiver<u64>,
) where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let router = server.router.clone();
    let filter = server.hooks.filter;
    let mut events = router.subscribe_raw();
    let (mut sink, mut stream) = ws.split();
    let (mut client, watching) = match open(&router, filter, &endpoint).await {
        Ok(opened) => opened,
        Err(reason) => {
            let close = CloseFrame {
                code: CloseCode::Policy,
                reason: reason.into(),
            };
            let _ = sink.send(Message::Close(Some(close))).await;
            return;
        }
    };
    let scale = server.hooks.scale.clone();
    let (replies, mut answered) = mpsc::unbounded_channel::<Reply>();
    let mut outbox = Vec::new();
    let mut gone = false;
    // Events were dropped since the last look at the held targets (RB-090-06).
    let mut lagged = false;
    loop {
        // Before anything the client sent is read: its proof may be void already.
        if revoked.has_changed().unwrap_or(true) {
            break;
        }
        tokio::select! {
            // A rotated token or a stopped proxy: this connection's proof is void.
            _ = revoked.changed() => break,
            frame = stream.next() => match frame {
                Some(Ok(Message::Text(text))) => {
                    match client.read_message(text.as_str(), scale.as_ref()) {
                        FromClient::Call(call) => {
                            if let Some(reply) = dispatch(&router, filter, call, &replies).await {
                                gone |= drain(&mut events, &mut client, &router, filter, &mut outbox, &mut lagged);
                                outbox.push(client.answer(&reply.0, call_result(reply.1), filter));
                            }
                        }
                        FromClient::Answer(answer) => outbox.push(answer),
                        FromClient::Drop => {}
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            Some((call, reply)) = answered.recv() => {
                // Every event the browser sent before this answer goes first.
                gone |= drain(&mut events, &mut client, &router, filter, &mut outbox, &mut lagged);
                outbox.push(client.answer(&call, call_result(reply), filter));
            }
            event = events.recv() => match event {
                Ok(event) => gone |= relay(&event, &mut client, &router, filter, &mut outbox),
                Err(RecvError::Lagged(missed)) => {
                    tracing::warn!(missed, "a CDP proxy client fell behind; events were dropped");
                    lagged = true;
                }
                Err(RecvError::Closed) => break,
            },
        }
        if std::mem::take(&mut lagged) {
            gone |= recheck(&router, &mut client, filter, &mut outbox).await;
        }
        let flushed = tokio::select! {
            _ = revoked.changed() => break,
            flushed = flush(&mut sink, &mut outbox) => flushed,
        };
        if flushed.is_err() || gone {
            break;
        }
    }
    let _ = tokio::time::timeout(CLOSE_LIMIT, sink.close()).await;
    // The socket goes now, not after the browser answered the detaches.
    drop((sink, stream));
    close(&router, &client, &watching).await;
    (server.hooks.on_end)(client.touched());
}

/// The client's root session for `endpoint` and the connection's [`watch`]; the reason when
/// there is none.
async fn open(
    router: &Arc<CdpRouter>,
    filter: &dyn rb_cdp::TargetFilter,
    endpoint: &Endpoint,
) -> Result<(ClientSession, String), &'static str> {
    let attached = match endpoint {
        Endpoint::Browser => router
            .call("Target.attachToBrowserTarget", json!({}), None)
            .await
            .map_err(|_| "no browser session")?,
        Endpoint::Page(target) => {
            if !visible(router, filter, target).await {
                return Err("No target with given id found");
            }
            router
                .call(
                    "Target.attachToTarget",
                    json!({ "targetId": target, "flatten": true }),
                    None,
                )
                .await
                .map_err(|_| "the page could not be attached")?
        }
        Endpoint::Version | Endpoint::List | Endpoint::Protocol => return Err("no socket"),
    };
    let session = attached
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or("no session")?
        .to_owned();
    let watching = match watch(router).await {
        Ok(watching) => watching,
        Err(reason) => {
            detach(router, &session, None).await;
            return Err(reason);
        }
    };
    let client = match endpoint {
        Endpoint::Page(target) => ClientSession::page(session, target.clone()),
        _ => ClientSession::browser(session),
    };
    Ok((client, watching))
}

/// A browser session of the connection's own that discovers the targets (RB-090-06): a target
/// the client holds that turns hidden later - a view navigated to an extension's page - reaches
/// [`ClientSession::read_event`] even when the client asked for no target events. It is never
/// the client's: its events are no session of the client's and are not forwarded.
async fn watch(router: &CdpRouter) -> Result<String, &'static str> {
    let attached = router
        .call("Target.attachToBrowserTarget", json!({}), None)
        .await
        .map_err(|_| "no browser session")?;
    let session = attached
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or("no session")?
        .to_owned();
    let discover = router
        .call(
            "Target.setDiscoverTargets",
            json!({ "discover": true }),
            Some(&session),
        )
        .await;
    if discover.is_err() {
        detach(router, &session, None).await;
        return Err("the targets cannot be watched");
    }
    Ok(session)
}

/// Detaches `session` on `on` (the app's own connection when `None`), whatever the answer.
async fn detach(router: &CdpRouter, session: &str, on: Option<&str>) {
    let _ = router
        .call(
            "Target.detachFromTarget",
            json!({ "sessionId": session }),
            on,
        )
        .await;
}

/// Whether `target` exists and no rule hides it.
async fn visible(router: &CdpRouter, filter: &dyn rb_cdp::TargetFilter, target: &str) -> bool {
    match router
        .call("Target.getTargetInfo", json!({ "targetId": target }), None)
        .await
    {
        Ok(reply) => reply
            .get("targetInfo")
            .is_some_and(|info| !hides_info(filter, info)),
        Err(_) => false,
    }
}

/// Sends `call` now, or - when it names a target - checks the target first in a task of its
/// own. The answer comes back at once or later through `replies`.
async fn dispatch(
    router: &Arc<CdpRouter>,
    filter: &'static dyn rb_cdp::TargetFilter,
    call: Call,
    replies: &mpsc::UnboundedSender<Reply>,
) -> Option<Reply> {
    let Some(target) = call.target_check.clone() else {
        let (method, params, session) = (
            call.method.clone(),
            call.params.clone(),
            call.session.clone(),
        );
        return send_ordered(router, method, params, Some(session), call, replies).await;
    };
    let router = router.clone();
    let replies = replies.clone();
    tokio::spawn(async move {
        let reply = if visible(&router, filter, &target).await {
            router
                .call(&call.method, call.params.clone(), Some(&call.session))
                .await
        } else {
            Err(no_target())
        };
        let _ = replies.send((call, reply));
    });
    None
}

/// The error a hidden or unknown target is answered with.
fn no_target() -> EngineError {
    EngineError::Cdp {
        method: String::new(),
        code: rb_cdp::session::INVALID_PARAMS,
        message: rb_cdp::session::NO_TARGET.to_owned(),
    }
}

fn call_result(reply: Result<Value, EngineError>) -> Result<Value, CallError> {
    reply.map_err(|error| match error {
        EngineError::Cdp { code, message, .. } => CallError { code, message },
        other => CallError {
            code: 0,
            message: other.to_string(),
        },
    })
}

/// Takes the events already received; `true` when the client's session is gone. `lagged` is
/// set when events were dropped.
fn drain(
    events: &mut broadcast::Receiver<Arc<CdpEvent>>,
    client: &mut ClientSession,
    router: &Arc<CdpRouter>,
    filter: &dyn rb_cdp::TargetFilter,
    outbox: &mut Vec<Value>,
    lagged: &mut bool,
) -> bool {
    let mut gone = false;
    loop {
        match events.try_recv() {
            Ok(event) => gone |= relay(&event, client, router, filter, outbox),
            Err(TryRecvError::Lagged(missed)) => {
                tracing::warn!(
                    missed,
                    "a CDP proxy client fell behind; events were dropped"
                );
                *lagged = true;
            }
            Err(TryRecvError::Empty | TryRecvError::Closed) => return gone,
        }
    }
}

/// Relays one event; `true` when the client's session is gone.
fn relay(
    event: &CdpEvent,
    client: &mut ClientSession,
    router: &Arc<CdpRouter>,
    filter: &dyn rb_cdp::TargetFilter,
    outbox: &mut Vec<Value>,
) -> bool {
    let outcome = client.read_event(
        &event.method,
        &event.params,
        event.session_id.as_deref(),
        filter,
    );
    deliver(outcome, client, router, outbox)
}

/// After events were dropped (RB-090-06): a dropped `targetInfoChanged` lets nothing hidden past,
/// so the info of every target the client holds is asked for again and judged as that event
/// would have been. `true` when the client's page turned hidden.
async fn recheck(
    router: &Arc<CdpRouter>,
    client: &mut ClientSession,
    filter: &dyn rb_cdp::TargetFilter,
    outbox: &mut Vec<Value>,
) -> bool {
    let mut gone = false;
    for target in client.held_targets() {
        // A target gone meanwhile ends its sessions by itself.
        let Ok(reply) = router
            .call("Target.getTargetInfo", json!({ "targetId": target }), None)
            .await
        else {
            continue;
        };
        if let Some(outcome) = reply
            .get("targetInfo")
            .and_then(|info| client.revoke_hidden(info, filter))
        {
            gone |= deliver(outcome, client, router, outbox);
        }
    }
    gone
}

/// Carries out what an event became; `true` when the client's session is gone.
fn deliver(
    outcome: ToClient,
    client: &ClientSession,
    router: &Arc<CdpRouter>,
    outbox: &mut Vec<Value>,
) -> bool {
    match outcome {
        ToClient::Forward(message) => outbox.push(message),
        ToClient::Skip => {}
        ToClient::DetachHidden { on, session } => {
            let router = router.clone();
            tokio::spawn(async move {
                let detached = router
                    .call(
                        "Target.detachFromTarget",
                        json!({ "sessionId": session }),
                        Some(&on),
                    )
                    .await;
                if let Err(error) = detached {
                    tracing::debug!(%error, "a hidden target's session was not detached");
                }
            });
        }
        ToClient::Revoke {
            detach: sessions,
            events,
        } => {
            tracing::info!(
                sessions = sessions.len(),
                "a CDP proxy client's target turned hidden; its session was taken"
            );
            outbox.extend(events);
            let router = router.clone();
            let root = client.root().to_owned();
            tokio::spawn(async move {
                for session in sessions {
                    detach(&router, &session, Some(&root)).await;
                }
            });
        }
        ToClient::Block { on, method, params } => {
            tracing::info!("a CDP proxy client's paused request for a hidden URL was failed");
            let router = router.clone();
            tokio::spawn(async move {
                if let Err(error) = router.call(&method, params, Some(&on)).await {
                    tracing::debug!(%error, "a paused request for a hidden URL was not failed");
                }
            });
        }
        ToClient::Gone => return true,
    }
    false
}

/// Detaches the client's sessions, children first, and the connection's [`watch`].
async fn close(router: &CdpRouter, client: &ClientSession, watching: &str) {
    for child in client.children() {
        detach(router, &child, Some(client.root())).await;
    }
    detach(router, client.root(), None).await;
    detach(router, watching, None).await;
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;
