//! WebSocket Gateway client.
//!
//! The gateway keeps a persistent WebSocket connection to Lolka, performs the
//! `HELLO` → `IDENTIFY`/`RESUME` handshake, sends heartbeats and automatically
//! reconnects (resuming the session when possible) using an exponential
//! backoff with jitter.
//!
//! Dispatch events (`op 0`) are forwarded to the client's dispatcher through a
//! bounded channel, so a slow event handler never delays heartbeats.
//!
//! You normally do not use this module directly: [`Client`](crate::Client)
//! wires it up for you.

use std::time::Duration;

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use sonic_rs::LazyValue;
use tokio::sync::{oneshot, watch};
use tokio::time::MissedTickBehavior;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use url::Url;

use crate::cache::Cache;
use crate::error::{Error, Result};
use crate::intents::Intents;
use crate::model::{close_code, opcode, IdentifyProperties, UpdatePresence};

/// Timeout for establishing the WebSocket connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Timeout for receiving `HELLO` after the connection is established.
const HELLO_TIMEOUT: Duration = Duration::from_secs(30);

/// Gateway connection settings.
#[derive(Debug, Clone)]
pub struct GatewayConfig {
    /// Intents sent with `IDENTIFY`.
    pub intents: Intents,
    /// Shard information `(shard_id, shard_count)`.
    ///
    /// When `None`, the `shard` field is omitted from `IDENTIFY`, which means
    /// the bot receives events from all shards (the right choice for bots that
    /// do not shard).
    pub shard: Option<(u64, u64)>,
    /// Initial presence sent with `IDENTIFY`.
    pub presence: Option<UpdatePresence>,
    /// Overrides the Gateway URL from `GET /gateway/bot` (useful for mock
    /// servers and local testing).
    pub gateway_url: Option<String>,
    /// `large_threshold` sent with `IDENTIFY` (50–250).
    pub large_threshold: Option<u16>,
    /// Connection properties sent with `IDENTIFY`.
    pub properties: IdentifyProperties,
    /// Base delay of the reconnect backoff.
    pub reconnect_base_delay: Duration,
    /// Maximum delay of the reconnect backoff.
    pub reconnect_max_delay: Duration,
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self {
            intents: Intents::DEFAULT,
            shard: None,
            presence: None,
            gateway_url: None,
            large_threshold: None,
            properties: IdentifyProperties::default(),
            reconnect_base_delay: Duration::from_secs(1),
            reconnect_max_delay: Duration::from_secs(30),
        }
    }
}

/// State that survives reconnects so that the session can be resumed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionState {
    /// Session id received in `READY`.
    pub session_id: Option<String>,
    /// `resume_gateway_url` received in `READY`.
    pub resume_url: Option<String>,
    /// Last sequence number (`s`) seen on the connection.
    pub seq: Option<u64>,
}

/// A raw dispatch event (`op 0`) forwarded to the dispatcher.
///
/// The frame is shared with the WebSocket reader instead of copying the event
/// payload: [`data`](Self::data) returns the original JSON slice of `d`.
#[derive(Clone)]
pub struct Dispatch {
    name: std::borrow::Cow<'static, str>,
    frame: Bytes,
    data_range: Option<(usize, usize)>,
}

impl Dispatch {
    /// Dispatch event name, for example `"MESSAGE_CREATE"`.
    #[inline]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Raw JSON of the `d` field (or `null` when the dispatch has no data).
    #[inline]
    pub fn data(&self) -> &[u8] {
        match self.data_range {
            Some((start, end)) => &self.frame[start..end],
            None => b"null",
        }
    }
}

impl std::fmt::Debug for Dispatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dispatch")
            .field("name", &self.name())
            .field("data_len", &self.data().len())
            .finish()
    }
}

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

#[derive(Deserialize)]
struct Envelope<'a> {
    op: u8,
    #[serde(default)]
    s: Option<u64>,
    #[serde(default, borrow)]
    t: Option<&'a str>,
    #[serde(default, borrow)]
    d: Option<LazyValue<'a>>,
}

#[derive(Deserialize)]
struct HelloData {
    #[serde(default)]
    heartbeat_interval: u64,
}

#[derive(Deserialize)]
struct ReadyMeta {
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    resume_gateway_url: Option<String>,
}

#[derive(Serialize)]
struct HeartbeatPayload {
    op: u8,
    d: Option<u64>,
}

#[derive(Serialize)]
struct IdentifyPayload<'a> {
    op: u8,
    d: IdentifyData<'a>,
}

#[derive(Serialize)]
struct IdentifyData<'a> {
    token: &'a str,
    intents: u32,
    properties: &'a IdentifyProperties,
    #[serde(skip_serializing_if = "Option::is_none")]
    shard: Option<[u64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    presence: Option<&'a UpdatePresence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    large_threshold: Option<u16>,
}

#[derive(Serialize)]
struct ResumePayload<'a> {
    op: u8,
    d: ResumeData<'a>,
}

#[derive(Serialize)]
struct ResumeData<'a> {
    token: &'a str,
    session_id: &'a str,
    seq: u64,
}

enum Outcome {
    /// The client asked us to stop.
    Shutdown,
    /// The connection ended and should be re-established.
    Reconnect {
        /// Whether the session must be discarded (IDENTIFY instead of RESUME).
        reset_session: bool,
        /// Whether the session was healthy before the disconnect.
        established: bool,
    },
}

enum ConnError {
    /// Reconnecting will not help (bad token, invalid intents, ...).
    Fatal(Error),
    /// Transient failure: reconnect with backoff.
    Retryable(Error),
}

impl From<Error> for ConnError {
    fn from(error: Error) -> Self {
        Self::Retryable(error)
    }
}

/// Connect to the Gateway and dispatch events until `shutdown` is signalled or
/// a fatal error occurs.
pub(crate) async fn run_gateway(
    config: GatewayConfig,
    token: String,
    initial_url: String,
    cache: Cache,
    tx: crate::client::DispatchSender,
    mut shutdown: watch::Receiver<bool>,
    done: oneshot::Sender<Result<()>>,
) {
    let result = gateway_loop(&config, &token, &initial_url, &cache, &tx, &mut shutdown).await;
    let _ = done.send(result);
}

async fn gateway_loop(
    config: &GatewayConfig,
    token: &str,
    initial_url: &str,
    cache: &Cache,
    tx: &crate::client::DispatchSender,
    shutdown: &mut watch::Receiver<bool>,
) -> Result<()> {
    let mut session = SessionState::default();
    let mut attempt: u32 = 0;

    loop {
        if *shutdown.borrow() {
            return Ok(());
        }

        let base = if session.session_id.is_some() {
            session
                .resume_url
                .clone()
                .filter(|url| !url.is_empty())
                .unwrap_or_else(|| initial_url.to_string())
        } else {
            initial_url.to_string()
        };
        let url = build_gateway_url(&base)?;

        match run_connection(&url, config, token, &mut session, cache, tx, shutdown).await {
            Ok(Outcome::Shutdown) => return Ok(()),
            Ok(Outcome::Reconnect {
                reset_session,
                established,
            }) => {
                if reset_session {
                    session = SessionState::default();
                }
                if established {
                    attempt = 0;
                }
                tracing::debug!(reset_session, established, "gateway reconnecting");
            }
            Err(ConnError::Fatal(error)) => return Err(error),
            Err(ConnError::Retryable(error)) => {
                // A close code that invalidates the session was already mapped
                // to Outcome::Reconnect, so the session can be kept here.
                tracing::warn!(%error, "gateway connection failed, reconnecting");
            }
        }

        tx.metrics
            .reconnects
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        attempt = attempt.saturating_add(1);
        let delay = backoff_delay(config, attempt);
        tracing::debug!(attempt, ?delay, "gateway reconnect backoff");
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            _ = wait_for_shutdown(shutdown) => return Ok(()),
        }
    }
}

async fn run_connection(
    url: &str,
    config: &GatewayConfig,
    token: &str,
    session: &mut SessionState,
    cache: &Cache,
    tx: &crate::client::DispatchSender,
    shutdown: &mut watch::Receiver<bool>,
) -> std::result::Result<Outcome, ConnError> {
    // ------------------------------------------------------------------
    // 1. Open the WebSocket connection.
    // ------------------------------------------------------------------
    let connect = tokio::time::timeout(CONNECT_TIMEOUT, connect_async(url));
    tokio::pin!(connect);
    let mut ws = tokio::select! {
        biased;
        _ = wait_for_shutdown(shutdown) => return Ok(Outcome::Shutdown),
        result = &mut connect => match result {
            Ok(Ok((ws, _response))) => ws,
            Ok(Err(error)) => return Err(ConnError::Retryable(Error::WebSocket(error))),
            Err(_) => return Err(ConnError::Retryable(Error::Gateway(format!(
                "timed out connecting to {url}"
            )))),
        }
    };
    tracing::debug!(%url, "gateway connection established");

    // ------------------------------------------------------------------
    // 2. Wait for HELLO (op 10) and read the heartbeat interval.
    // ------------------------------------------------------------------
    let hello_deadline = tokio::time::sleep(HELLO_TIMEOUT);
    tokio::pin!(hello_deadline);
    let heartbeat_interval = loop {
        tokio::select! {
            biased;
            _ = wait_for_shutdown(shutdown) => {
                let _ = ws.close(None).await;
                return Ok(Outcome::Shutdown);
            }
            _ = &mut hello_deadline => {
                return Err(ConnError::Retryable(Error::Gateway("timed out waiting for HELLO".into())));
            }
            incoming = ws.next() => {
                let Some(incoming) = incoming else {
                    return Err(ConnError::Retryable(Error::Gateway("connection closed before HELLO".into())));
                };
                let message = match incoming {
                    Ok(message) => message,
                    Err(error) => return Err(ConnError::Retryable(Error::WebSocket(error))),
                };
                match message {
                    WsMessage::Text(text) => {
                        let envelope = parse_envelope(text.as_bytes()).map_err(ConnError::Retryable)?;
                        if envelope.op != opcode::HELLO {
                            return Err(ConnError::Retryable(Error::Gateway(format!(
                                "expected HELLO (op 10), got op {}",
                                envelope.op
                            ))));
                        }
                        let data = envelope
                            .d
                            .as_ref()
                            .ok_or_else(|| ConnError::Retryable(Error::Gateway("HELLO without data".into())))
                            .and_then(|raw| {
                                sonic_rs::from_slice::<HelloData>(raw.as_raw_str().as_bytes())
                                    .map_err(|error| ConnError::Retryable(Error::from(error)))
                            })?;
                        if data.heartbeat_interval == 0 {
                            return Err(ConnError::Retryable(Error::Gateway(
                                "HELLO reported a zero heartbeat interval".into(),
                            )));
                        }
                        break Duration::from_millis(data.heartbeat_interval);
                    }
                    WsMessage::Close(frame) => {
                        let _ = ws.close(None).await;
                        return close_outcome(frame, shutdown, false);
                    }
                    _ => continue,
                }
            }
        }
    };

    // ------------------------------------------------------------------
    // 3. Send IDENTIFY or RESUME.
    // ------------------------------------------------------------------
    let resuming = session.session_id.is_some() && session.seq.is_some();
    if resuming {
        let payload = ResumePayload {
            op: opcode::RESUME,
            d: ResumeData {
                token,
                session_id: session.session_id.as_deref().unwrap_or_default(),
                seq: session.seq.unwrap_or(0),
            },
        };
        send_json(&mut ws, &payload)
            .await
            .map_err(ConnError::Retryable)?;
        tracing::debug!(seq = session.seq, "gateway RESUME sent");
    } else {
        let payload = IdentifyPayload {
            op: opcode::IDENTIFY,
            d: IdentifyData {
                token,
                intents: config.intents.bits(),
                properties: &config.properties,
                shard: config.shard.map(|(id, count)| [id, count]),
                presence: config.presence.as_ref(),
                large_threshold: config.large_threshold,
            },
        };
        send_json(&mut ws, &payload)
            .await
            .map_err(ConnError::Retryable)?;
        tracing::debug!(intents = config.intents.bits(), "gateway IDENTIFY sent");
    }

    // ------------------------------------------------------------------
    // 4. Heartbeats and incoming frames.
    // ------------------------------------------------------------------
    let mut heartbeat = tokio::time::interval_at(
        tokio::time::Instant::now() + heartbeat_interval,
        heartbeat_interval,
    );
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut awaiting_ack = false;
    let mut last_heartbeat: Option<tokio::time::Instant> = None;
    let mut established = false;

    loop {
        tokio::select! {
            biased;
            _ = wait_for_shutdown(shutdown) => {
                let _ = ws.close(None).await;
                return Ok(Outcome::Shutdown);
            }
            _ = heartbeat.tick() => {
                if awaiting_ack {
                    tracing::warn!("gateway heartbeat ACK was not received in time, reconnecting");
                    return Ok(Outcome::Reconnect { reset_session: false, established });
                }
                let payload = HeartbeatPayload { op: opcode::HEARTBEAT, d: session.seq };
                send_json(&mut ws, &payload).await.map_err(ConnError::Retryable)?;
                awaiting_ack = true;
                last_heartbeat = Some(tokio::time::Instant::now());
            }
            incoming = ws.next() => {
                let Some(incoming) = incoming else {
                    return Ok(Outcome::Reconnect { reset_session: false, established });
                };
                let message = match incoming {
                    Ok(message) => message,
                    Err(error) => return Err(ConnError::Retryable(Error::WebSocket(error))),
                };
                match message {
                    WsMessage::Text(text) => {
                        let envelope = parse_envelope(text.as_bytes()).map_err(ConnError::Retryable)?;
                        match envelope.op {
                            opcode::DISPATCH => {
                                if let Some(seq) = envelope.s {
                                    session.seq = Some(seq);
                                }
                                let Some(name) = envelope.t else { continue; };
                                let raw = envelope
                                    .d
                                    .as_ref()
                                    .map(|raw| raw.as_raw_str().as_bytes())
                                    .unwrap_or(b"null");
                                // `LazyValue` borrows from the WebSocket frame.
                                // Remember the byte range and move the frame's
                                // ref-counted buffer through the channel: no
                                // per-event `Vec` copy of the payload.
                                let data_range = envelope.d.as_ref().map(|_| {
                                    let frame_start = text.as_ptr() as usize;
                                    let start = raw.as_ptr() as usize - frame_start;
                                    (start, start + raw.len())
                                });

                                match name {
                                    "READY" => {
                                        match sonic_rs::from_slice::<ReadyMeta>(raw) {
                                            Ok(meta) => {
                                                if let Some(session_id) = meta.session_id {
                                                    session.session_id = Some(session_id);
                                                }
                                                if let Some(url) = meta.resume_gateway_url {
                                                    if !url.is_empty() {
                                                        session.resume_url = Some(url);
                                                    }
                                                }
                                            }
                                            Err(error) => {
                                                tracing::warn!(%error, "failed to read session info from READY");
                                            }
                                        }
                                        established = true;
                                        tracing::info!("gateway session ready");
                                    }
                                    "RESUMED" => {
                                        established = true;
                                        tracing::info!("gateway session resumed");
                                    }
                                    _ => {}
                                }

                                let dispatch = Dispatch {
                                    name: crate::event::canonical_name(name),
                                    frame: Bytes::from(text),
                                    data_range,
                                };
                                if !tx.push(dispatch).map_err(ConnError::Fatal)? {
                                    let _ = ws.close(None).await;
                                    return Ok(Outcome::Shutdown);
                                }
                            }
                            opcode::HEARTBEAT => {
                                // The server asked for an immediate heartbeat.
                                let payload = HeartbeatPayload { op: opcode::HEARTBEAT, d: session.seq };
                                send_json(&mut ws, &payload).await.map_err(ConnError::Retryable)?;
                                awaiting_ack = true;
                                last_heartbeat = Some(tokio::time::Instant::now());
                            }
                            opcode::HEARTBEAT_ACK => {
                                awaiting_ack = false;
                                if let Some(sent) = last_heartbeat.take() {
                                    let latency = sent.elapsed().as_millis().min(u32::MAX as u128) as u32;
                                    cache.set_latency(latency);
                                }
                            }
                            opcode::RECONNECT => {
                                tracing::debug!("gateway requested reconnect (op 7)");
                                let _ = ws.close(None).await;
                                return Ok(Outcome::Reconnect { reset_session: false, established });
                            }
                            opcode::INVALID_SESSION => {
                                let resumable = envelope
                                    .d
                                    .as_ref()
                                    .and_then(|raw| sonic_rs::from_slice::<bool>(raw.as_raw_str().as_bytes()).ok())
                                    .unwrap_or(false);
                                tracing::debug!(resumable, "gateway reported an invalid session (op 9)");
                                return Ok(Outcome::Reconnect { reset_session: !resumable, established: false });
                            }
                            other => {
                                tracing::debug!(op = other, "ignoring unknown gateway opcode");
                            }
                        }
                    }
                    WsMessage::Close(frame) => {
                        let _ = ws.close(None).await;
                        return close_outcome(frame, shutdown, established);
                    }
                    _ => {}
                }
            }
        }
    }
}

fn close_outcome(
    frame: Option<CloseFrame>,
    shutdown: &watch::Receiver<bool>,
    established: bool,
) -> std::result::Result<Outcome, ConnError> {
    let code = frame
        .as_ref()
        .map(|frame| u16::from(frame.code))
        .unwrap_or(close_code::NORMAL);
    let reason = frame
        .as_ref()
        .map(|frame| frame.reason.to_string())
        .unwrap_or_default();

    if close_code::is_fatal(code) {
        return Err(ConnError::Fatal(Error::GatewayClosed { code, reason }));
    }
    if code == close_code::NORMAL && *shutdown.borrow() {
        return Ok(Outcome::Shutdown);
    }
    if close_code::invalidates_session(code) {
        return Ok(Outcome::Reconnect {
            reset_session: true,
            established: false,
        });
    }
    Ok(Outcome::Reconnect {
        reset_session: false,
        established,
    })
}

fn parse_envelope(bytes: &[u8]) -> Result<Envelope<'_>> {
    sonic_rs::from_slice(bytes).map_err(Error::from)
}

async fn send_json<S: Serialize>(ws: &mut WsStream, payload: &S) -> Result<()> {
    let text = sonic_rs::to_string(payload)?;
    ws.send(WsMessage::text(text)).await?;
    Ok(())
}

async fn wait_for_shutdown(shutdown: &mut watch::Receiver<bool>) -> bool {
    loop {
        if *shutdown.borrow() {
            return true;
        }
        if shutdown.changed().await.is_err() {
            return true;
        }
    }
}

/// Append `v=10&encoding=json` to a Gateway URL unless they are already there.
fn build_gateway_url(base: &str) -> Result<String> {
    let mut url = Url::parse(base)
        .map_err(|error| Error::Gateway(format!("invalid gateway URL {base:?}: {error}")))?;
    let has_version = url.query_pairs().any(|(key, _)| key == "v");
    let has_encoding = url.query_pairs().any(|(key, _)| key == "encoding");
    if !has_version || !has_encoding {
        let mut pairs = url.query_pairs_mut();
        if !has_version {
            pairs.append_pair("v", "10");
        }
        if !has_encoding {
            pairs.append_pair("encoding", "json");
        }
    }
    Ok(url.to_string())
}

/// Exponential backoff with additive jitter, capped at `reconnect_max_delay`.
fn backoff_delay(config: &GatewayConfig, attempt: u32) -> Duration {
    let base = config.reconnect_base_delay.as_millis() as u64;
    let max = config.reconnect_max_delay.as_millis() as u64;
    if base == 0 || max == 0 {
        return Duration::ZERO;
    }
    let exponent = attempt.saturating_sub(1).min(20);
    let raw = base.saturating_mul(1u64 << exponent).min(max);
    let jitter = fastrand::u64(0..=(raw / 4).max(1));
    Duration::from_millis(raw.saturating_add(jitter).min(max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gateway_url_gets_version_and_encoding() {
        assert_eq!(
            build_gateway_url("wss://lolka.app/ws/bot").unwrap(),
            "wss://lolka.app/ws/bot?v=10&encoding=json"
        );
        // Existing parameters are preserved and not duplicated.
        assert_eq!(
            build_gateway_url("wss://lolka.app/ws/bot?v=10&encoding=json").unwrap(),
            "wss://lolka.app/ws/bot?v=10&encoding=json"
        );
        assert_eq!(
            build_gateway_url("ws://127.0.0.1:9000/?foo=bar").unwrap(),
            "ws://127.0.0.1:9000/?foo=bar&v=10&encoding=json"
        );
        assert!(build_gateway_url("not a url").is_err());
    }

    #[test]
    fn backoff_grows_and_is_capped() {
        let config = GatewayConfig {
            reconnect_base_delay: Duration::from_millis(100),
            reconnect_max_delay: Duration::from_millis(500),
            ..GatewayConfig::default()
        };
        let first = backoff_delay(&config, 1);
        assert!(first >= Duration::from_millis(100) && first <= Duration::from_millis(500));
        for attempt in 1..20 {
            let delay = backoff_delay(&config, attempt);
            assert!(
                delay >= Duration::from_millis(100),
                "attempt {attempt}: {delay:?}"
            );
            assert!(
                delay <= Duration::from_millis(500),
                "attempt {attempt}: {delay:?}"
            );
        }
        let zero = GatewayConfig {
            reconnect_base_delay: Duration::ZERO,
            reconnect_max_delay: Duration::ZERO,
            ..GatewayConfig::default()
        };
        assert_eq!(backoff_delay(&zero, 3), Duration::ZERO);
    }

    #[test]
    fn envelope_parses_lazily() {
        let frame = br#"{"op":0,"s":7,"t":"MESSAGE_CREATE","d":{"id":"1","content":"hi"}}"#;
        let envelope = parse_envelope(frame).unwrap();
        assert_eq!(envelope.op, opcode::DISPATCH);
        assert_eq!(envelope.s, Some(7));
        assert_eq!(envelope.t, Some("MESSAGE_CREATE"));
        assert_eq!(
            envelope.d.unwrap().as_raw_str(),
            r#"{"id":"1","content":"hi"}"#
        );
    }
}
