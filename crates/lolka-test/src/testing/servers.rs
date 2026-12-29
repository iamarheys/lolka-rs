//! Shared helpers for integration tests: a tiny scripted HTTP server and a
//! scripted WebSocket server.
#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::frame::Utf8Bytes;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::Message as WsMessage;

/// A request captured by [`MockHttpServer`].
#[derive(Debug, Clone)]
pub struct RecordedRequest {
    /// HTTP method (`GET`, `POST`, ...).
    pub method: String,
    /// Request target as sent by the client (path + query).
    pub target: String,
    /// Path without the query string.
    pub path: String,
    /// Raw query string without `?`.
    pub query: String,
    /// Lower-cased header names mapped to trimmed values.
    pub headers: HashMap<String, String>,
    /// Request body decoded as UTF-8 (empty for requests without a body).
    pub body: String,
    /// When the request was received.
    pub received_at: Instant,
}

impl RecordedRequest {
    /// A header value by (case-insensitive) name.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    /// Parse the body as JSON.
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("invalid JSON body {:?}: {error}", self.body))
    }

    /// Query parameters parsed from the raw query string.
    pub fn query_params(&self) -> HashMap<String, String> {
        self.query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((key, value)) => (key.to_string(), value.to_string()),
                None => (pair.to_string(), String::new()),
            })
            .collect()
    }
}

/// A scripted HTTP response.
#[derive(Debug, Clone)]
pub struct MockResponse {
    /// HTTP status code.
    pub status: u16,
    /// Extra response headers.
    pub headers: Vec<(String, String)>,
    /// Response body.
    pub body: String,
}

impl MockResponse {
    /// A JSON response with the given status.
    pub fn json(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: body.into(),
        }
    }

    /// `200 OK` with a JSON body.
    pub fn ok(body: impl Into<String>) -> Self {
        Self::json(200, body)
    }

    /// A response with the given status and an empty body.
    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: String::new(),
        }
    }

    /// Add a response header.
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

struct HttpState {
    responses: VecDeque<MockResponse>,
    requests: Vec<RecordedRequest>,
}

struct ListenerGuard(tokio::task::AbortHandle);
impl Drop for ListenerGuard {
    fn drop(&mut self) {
        self.0.abort();
    }
}
/// Scripted loopback server. Stops accepting when the last handle drops.
#[derive(Clone)]
pub struct MockHttpServer {
    _guard: Arc<ListenerGuard>,
    addr: SocketAddr,
    state: Arc<Mutex<HttpState>>,
}

impl MockHttpServer {
    /// Start a server that will answer the given responses one by one.
    ///
    /// Requests beyond the scripted list receive `500` with a hint.
    pub async fn start(responses: Vec<MockResponse>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock http");
        let addr = listener.local_addr().expect("local addr");
        let state = Arc::new(Mutex::new(HttpState {
            responses: responses.into(),
            requests: Vec::new(),
        }));
        let accept_state = state.clone();
        let accept = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let state = accept_state.clone();
                tokio::spawn(async move {
                    handle_http_connection(stream, state).await;
                });
            }
        });
        Self {
            addr,
            state,
            _guard: Arc::new(ListenerGuard(accept.abort_handle())),
        }
    }

    /// Full API base URL including `/api/bot/v10`.
    pub fn base_url(&self) -> String {
        format!("http://{}/api/bot/v10", self.addr)
    }

    /// Raw host URL (useful for custom paths).
    pub fn host(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// All requests received so far.
    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.state.lock().unwrap().requests.clone()
    }

    /// Take the recorded requests, leaving the list empty.
    pub fn take_requests(&self) -> Vec<RecordedRequest> {
        std::mem::take(&mut self.state.lock().unwrap().requests)
    }

    /// Append a response to the script.
    pub fn push(&self, response: MockResponse) {
        self.state.lock().unwrap().responses.push_back(response);
    }

    /// Number of scripted responses that were not consumed yet.
    pub fn remaining(&self) -> usize {
        self.state.lock().unwrap().responses.len()
    }
}

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

async fn handle_http_connection(mut stream: TcpStream, state: Arc<Mutex<HttpState>>) {
    let mut buffer: Vec<u8> = Vec::with_capacity(4096);
    let mut temp = [0u8; 4096];

    let header_end = loop {
        if let Some(position) = find_header_end(&buffer) {
            break position;
        }
        match stream.read(&mut temp).await {
            Ok(0) | Err(_) => return,
            Ok(read) => buffer.extend_from_slice(&temp[..read]),
        }
    };

    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or_default().to_string();

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }

    let content_length: usize = headers
        .get("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut body = buffer[header_end + 4..].to_vec();
    while body.len() < content_length {
        match stream.read(&mut temp).await {
            Ok(0) | Err(_) => break,
            Ok(read) => body.extend_from_slice(&temp[..read]),
        }
    }
    body.truncate(content_length);

    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path.to_string(), query.to_string()),
        None => (target.clone(), String::new()),
    };

    let response = {
        let mut state = state.lock().unwrap();
        state.requests.push(RecordedRequest {
            method,
            target: target.clone(),
            path,
            query,
            headers,
            body: String::from_utf8_lossy(&body).into_owned(),
            received_at: Instant::now(),
        });
        state.responses.pop_front().unwrap_or_else(|| {
            MockResponse::json(
                500,
                r#"{"message":"mock server: no scripted response left"}"#,
            )
        })
    };

    let reason = match response.status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Status",
    };
    let mut out = format!("HTTP/1.1 {} {}\r\n", response.status, reason);
    for (name, value) in &response.headers {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    let has_length = response
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("content-length"));
    if !has_length {
        out.push_str(&format!("Content-Length: {}\r\n", response.body.len()));
    }
    out.push_str("Connection: close\r\n\r\n");
    out.push_str(&response.body);
    let _ = stream.write_all(out.as_bytes()).await;
    let _ = stream.flush().await;
    let _ = stream.shutdown().await;
}

// ---------------------------------------------------------------------------
// Scripted WebSocket server
// ---------------------------------------------------------------------------

/// An item observed on a server-side WebSocket connection.
#[derive(Debug, Clone)]
pub enum WsEvent {
    /// A text frame sent by the client.
    Text(String),
    /// The client closed the connection (code, reason).
    Closed(Option<(u16, String)>),
    /// Transport error / stream ended unexpectedly.
    Failed(String),
}

/// The server side of one accepted WebSocket connection.
pub struct WsConn {
    /// Request path (for example `/ws/bot`).
    pub path: String,
    /// Raw query string of the upgrade request.
    pub query: String,
    incoming: mpsc::UnboundedReceiver<WsEvent>,
    outgoing: mpsc::UnboundedSender<WsMessage>,
}

impl WsConn {
    /// Send a text frame.
    pub fn send_text(&self, text: impl Into<String>) {
        let _ = self.outgoing.send(WsMessage::text(text.into()));
    }

    /// Send a JSON value as a text frame.
    pub fn send_json(&self, value: serde_json::Value) {
        self.send_text(value.to_string());
    }

    /// Send a HELLO (op 10) frame.
    pub fn send_hello(&self, heartbeat_interval_ms: u64) {
        self.send_json(serde_json::json!({
            "op": 10,
            "d": { "heartbeat_interval": heartbeat_interval_ms }
        }));
    }

    /// Send a HEARTBEAT_ACK (op 11) frame.
    pub fn send_ack(&self) {
        self.send_json(serde_json::json!({ "op": 11 }));
    }

    /// Send a DISPATCH (op 0) frame.
    pub fn send_dispatch(&self, name: &str, seq: u64, data: serde_json::Value) {
        self.send_json(serde_json::json!({
            "op": 0,
            "s": seq,
            "t": name,
            "d": data
        }));
    }

    /// Send a close frame with the given code and reason.
    pub fn close_with(&self, code: u16, reason: &str) {
        let _ = self.outgoing.send(WsMessage::Close(Some(CloseFrame {
            code: CloseCode::from(code),
            reason: Utf8Bytes::from(reason),
        })));
    }

    /// Wait for the next incoming event (up to 5 seconds).
    pub async fn recv_event(&mut self) -> WsEvent {
        match tokio::time::timeout(Duration::from_secs(5), self.incoming.recv()).await {
            Ok(Some(event)) => event,
            Ok(None) => panic!("websocket connection ended unexpectedly"),
            Err(_) => panic!("timed out waiting for a websocket frame from the client"),
        }
    }

    /// Wait for the next JSON text frame from the client.
    pub async fn recv_json(&mut self) -> serde_json::Value {
        match self.recv_event().await {
            WsEvent::Text(text) => serde_json::from_str(&text)
                .unwrap_or_else(|error| panic!("client sent invalid JSON {text:?}: {error}")),
            WsEvent::Closed(frame) => {
                panic!("client closed the connection while a frame was expected: {frame:?}")
            }
            WsEvent::Failed(error) => panic!("websocket failed: {error}"),
        }
    }

    /// Receive a JSON frame if one arrives within `timeout`.
    pub async fn recv_json_timeout(&mut self, timeout: Duration) -> Option<serde_json::Value> {
        let deadline = tokio::time::Instant::now() + timeout;
        match tokio::time::timeout_at(deadline, self.incoming.recv()).await {
            Ok(Some(WsEvent::Text(text))) => {
                Some(serde_json::from_str(&text).expect("client sent invalid JSON"))
            }
            Ok(Some(WsEvent::Closed(_))) | Ok(Some(WsEvent::Failed(_))) | Ok(None) | Err(_) => None,
        }
    }

    /// Drain events until the client closes the connection, returning the close frame.
    pub async fn wait_for_client_close(
        &mut self,
        timeout: Duration,
    ) -> Option<Option<(u16, String)>> {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            match tokio::time::timeout_at(deadline, self.incoming.recv()).await {
                Ok(Some(WsEvent::Closed(frame))) => return Some(frame),
                Ok(Some(WsEvent::Text(_))) => continue,
                Ok(Some(WsEvent::Failed(_))) | Ok(None) | Err(_) => return None,
            }
        }
    }
}

/// A WebSocket server that hands every accepted connection to the test.
pub struct WsServer {
    url: String,
    host: String,
    conns: mpsc::UnboundedReceiver<WsConn>,
    accept_task: tokio::task::JoinHandle<()>,
}

impl WsServer {
    /// Start a server on a random local port.
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock ws");
        let addr = listener.local_addr().expect("local addr");
        let (conn_tx, conn_rx) = mpsc::unbounded_channel::<WsConn>();
        let accept_task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let conn_tx = conn_tx.clone();
                tokio::spawn(async move {
                    let slot: Arc<Mutex<(String, String)>> =
                        Arc::new(Mutex::new((String::new(), String::new())));
                    let callback_slot = slot.clone();
                    let callback = move |request: &tokio_tungstenite::tungstenite::handshake::server::Request,
                                         response: tokio_tungstenite::tungstenite::handshake::server::Response| {
                        let mut slot = callback_slot.lock().unwrap();
                        slot.0 = request.uri().path().to_string();
                        slot.1 = request.uri().query().unwrap_or("").to_string();
                        Ok(response)
                    };
                    let ws = match tokio_tungstenite::accept_hdr_async(stream, callback).await {
                        Ok(ws) => ws,
                        Err(_) => return,
                    };
                    let (path, query) = {
                        let slot = slot.lock().unwrap();
                        slot.clone()
                    };
                    let (mut sink, mut stream) = ws.split();
                    let (in_tx, in_rx) = mpsc::unbounded_channel::<WsEvent>();
                    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<WsMessage>();

                    tokio::spawn(async move {
                        while let Some(message) = out_rx.recv().await {
                            if sink.send(message).await.is_err() {
                                break;
                            }
                        }
                    });
                    tokio::spawn(async move {
                        while let Some(item) = stream.next().await {
                            match item {
                                Ok(WsMessage::Text(text)) => {
                                    if in_tx.send(WsEvent::Text(text.to_string())).is_err() {
                                        break;
                                    }
                                }
                                Ok(WsMessage::Close(frame)) => {
                                    let _ = in_tx.send(WsEvent::Closed(frame.map(|frame| {
                                        (u16::from(frame.code), frame.reason.to_string())
                                    })));
                                    break;
                                }
                                Ok(_) => {}
                                Err(error) => {
                                    let _ = in_tx.send(WsEvent::Failed(error.to_string()));
                                    break;
                                }
                            }
                        }
                    });

                    let _ = conn_tx.send(WsConn {
                        path,
                        query,
                        incoming: in_rx,
                        outgoing: out_tx,
                    });
                });
            }
        });
        Self {
            url: format!("ws://{addr}/ws/bot"),
            host: format!("ws://{addr}"),
            conns: conn_rx,
            accept_task,
        }
    }

    /// Default gateway URL (`ws://127.0.0.1:port/ws/bot`).
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Raw host URL without a path (`ws://127.0.0.1:port`).
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Wait for the next client connection (up to 5 seconds).
    pub async fn accept(&mut self) -> WsConn {
        match tokio::time::timeout(Duration::from_secs(5), self.conns.recv()).await {
            Ok(Some(conn)) => conn,
            Ok(None) => panic!("ws server stopped"),
            Err(_) => panic!("timed out waiting for the client to connect"),
        }
    }

    /// Wait for the next client connection for at most `timeout`.
    pub async fn accept_timeout(&mut self, timeout: Duration) -> Option<WsConn> {
        tokio::time::timeout(timeout, self.conns.recv())
            .await
            .ok()
            .flatten()
    }
}

impl Drop for WsServer {
    fn drop(&mut self) {
        self.accept_task.abort();
    }
}
