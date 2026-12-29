//! Gateway tests against a scripted local WebSocket server.

mod common;

use std::time::{Duration, Instant};

use common::{MockHttpServer, MockResponse, WsServer};
use lolka::model::*;
use lolka::prelude::*;
use tokio::sync::{mpsc, oneshot};

const GUILD_CREATE: &str = include_str!("fixtures/guild_create.json");

fn message_json(id: &str, content: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "channel_id": "9000000000000001",
        "guild_id": "9000000000000002",
        "author": { "id": "9000000000000003", "username": "demo", "global_name": "demo-user", "bot": false },
        "content": content,
        "timestamp": "2026-12-23T12:00:00.000Z",
        "edited_timestamp": null,
        "tts": false,
        "mention_everyone": false,
        "mentions": [],
        "mention_roles": [],
        "attachments": [],
        "embeds": [],
        "pinned": false,
        "type": 0
    })
}

fn ready_payload(session: &str, resume_url: Option<&str>) -> serde_json::Value {
    let mut value = serde_json::json!({
        "v": 10,
        "user": {
            "id": "9000000000000000",
            "username": "demo_bot",
            "discriminator": "0000",
            "global_name": null,
            "avatar": null,
            "bot": true,
            "system": false,
            "flags": 0,
            "public_flags": 0
        },
        "application": { "id": "9000000000000004", "flags": 0 },
        "guilds": [ { "id": "9000000000000002", "unavailable": true } ],
        "session_id": session,
        "shard": [0, 1]
    });
    if let Some(url) = resume_url {
        value["resume_gateway_url"] = serde_json::json!(url);
    }
    value
}

fn interaction_json(command: &str) -> serde_json::Value {
    serde_json::json!({
        "id": "900",
        "application_id": "9000000000000004",
        "type": 2,
        "token": "interaction-token",
        "version": 1,
        "guild_id": "9000000000000002",
        "channel_id": "9000000000000001",
        "member": {
            "user": { "id": "9000000000000003", "username": "demo" },
            "roles": [],
            "nick": null
        },
        "data": {
            "id": "42",
            "name": command,
            "type": 1,
            "options": [ { "name": "text", "type": 3, "value": "привет   мир" } ]
        }
    })
}

#[derive(Debug, Clone, PartialEq)]
enum Seen {
    Ready {
        user: String,
        session: String,
        app: Option<u64>,
    },
    Resumed,
    Guild {
        id: u64,
        name: String,
        channels: usize,
    },
    Message(String),
    Interaction(String),
    Error(String),
    Shutdown,
}

struct Recorder {
    tx: mpsc::UnboundedSender<Seen>,
    delay_on_message: Option<Duration>,
}

impl Recorder {
    fn new(tx: mpsc::UnboundedSender<Seen>) -> Self {
        Self {
            tx,
            delay_on_message: None,
        }
    }

    fn with_message_delay(mut self, delay: Duration) -> Self {
        self.delay_on_message = Some(delay);
        self
    }

    fn send(&self, seen: Seen) {
        let _ = self.tx.send(seen);
    }
}

#[lolka::async_trait]
impl EventHandler for Recorder {
    async fn ready(&self, ctx: &Context, ready: &Ready) {
        // The cache must already contain the bot user when the handler runs.
        assert_eq!(ctx.cache().user_id(), Some(ready.user.id));
        self.send(Seen::Ready {
            user: ready.user.username.clone(),
            session: ready.session_id.clone(),
            app: ready.application.as_ref().map(|app| app.id.get()),
        });
    }

    async fn resumed(&self, _ctx: &Context) {
        self.send(Seen::Resumed);
    }

    async fn guild_create(&self, ctx: &Context, guild: &Guild) {
        let cached = ctx
            .cache()
            .guild(guild.id)
            .expect("guild must be cached before the handler");
        assert_eq!(cached.name, guild.name);
        self.send(Seen::Guild {
            id: guild.id.get(),
            name: guild.name.clone(),
            channels: guild.channels.len(),
        });
    }

    async fn message_create(&self, _ctx: &Context, message: &Message) {
        if let Some(delay) = self.delay_on_message {
            tokio::time::sleep(delay).await;
        }
        self.send(Seen::Message(message.content.clone()));
    }

    async fn interaction_create(&self, _ctx: &Context, interaction: &Interaction) {
        self.send(Seen::Interaction(
            interaction.command_name().unwrap_or("?").to_string(),
        ));
    }

    async fn on_error(&self, _ctx: &Context, error: &Error) {
        self.send(Seen::Error(error.to_string()));
    }

    async fn shutdown(&self, _ctx: &Context) {
        self.send(Seen::Shutdown);
    }
}

async fn next_seen(rx: &mut mpsc::UnboundedReceiver<Seen>) -> Seen {
    match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await {
        Ok(Some(seen)) => seen,
        Ok(None) => panic!("event channel closed unexpectedly"),
        Err(_) => panic!("timed out waiting for a handler event"),
    }
}

async fn finish_client(
    handle: tokio::task::JoinHandle<lolka::Result<()>>,
    seen: &mut mpsc::UnboundedReceiver<Seen>,
    expect_shutdown_hook: bool,
) -> lolka::Result<()> {
    let result = match tokio::time::timeout(Duration::from_secs(5), handle).await {
        Ok(joined) => joined.expect("client task panicked"),
        Err(_) => panic!("client did not stop in time"),
    };
    if expect_shutdown_hook {
        let mut got_shutdown = false;
        while let Ok(item) = seen.try_recv() {
            if item == Seen::Shutdown {
                got_shutdown = true;
            }
        }
        assert!(got_shutdown, "shutdown hook was not called");
    }
    result
}

#[tokio::test]
async fn handshake_dispatches_events_and_heartbeats() {
    let mut server = WsServer::start().await;
    let (seen_tx, mut seen_rx) = mpsc::unbounded_channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let client = Client::builder("test-token")
        .gateway(server.url())
        .intents(Intents::GUILDS | Intents::GUILD_MESSAGES | Intents::MESSAGE_CONTENT)
        .shard(3, 8)
        .presence(UpdatePresence::online(vec![Activity::playing("Clippy")]).status("idle"))
        .large_threshold(100)
        .properties(IdentifyProperties {
            os: "Linux".into(),
            browser: "lolka-rs-test".into(),
            device: "ci".into(),
        })
        .reconnect_base_delay(Duration::from_millis(20))
        .reconnect_max_delay(Duration::from_millis(60))
        .handler(Recorder::new(seen_tx))
        .build()
        .expect("build client");
    let cache = client.cache().clone();
    let handle = tokio::spawn(async move {
        client
            .run_until(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });

    // 1. Connection URL and HELLO.
    let mut conn = server.accept().await;
    assert_eq!(conn.path, "/ws/bot");
    assert_eq!(conn.query, "v=10&encoding=json");
    conn.send_hello(100);

    // 2. IDENTIFY carries token, intents, shard, presence and properties.
    let identify = conn.recv_json().await;
    assert_eq!(identify["op"], 2);
    let data = &identify["d"];
    assert_eq!(data["token"], "test-token");
    assert_eq!(
        data["intents"],
        (Intents::GUILDS | Intents::GUILD_MESSAGES | Intents::MESSAGE_CONTENT).bits()
    );
    assert_eq!(data["shard"], serde_json::json!([3, 8]));
    assert_eq!(data["large_threshold"], 100);
    assert_eq!(
        data["properties"],
        serde_json::json!({ "os": "Linux", "browser": "lolka-rs-test", "device": "ci" })
    );
    assert_eq!(
        data["presence"],
        serde_json::json!({
            "since": null,
            "activities": [ { "name": "Clippy", "type": 0 } ],
            "status": "idle",
            "afk": false
        })
    );

    // 3. READY and dispatches are delivered in order.
    let resume_url = format!("{}/resume", server.host());
    conn.send_dispatch("READY", 1, ready_payload("sess-1", Some(&resume_url)));
    conn.send_dispatch(
        "GUILD_CREATE",
        2,
        serde_json::from_str(GUILD_CREATE).unwrap(),
    );
    conn.send_dispatch("MESSAGE_CREATE", 3, message_json("501", "привет   мир!!"));
    conn.send_dispatch("INTERACTION_CREATE", 4, interaction_json("clippy"));

    assert_eq!(
        next_seen(&mut seen_rx).await,
        Seen::Ready {
            user: "demo_bot".into(),
            session: "sess-1".into(),
            app: Some(9000000000000004),
        }
    );
    assert_eq!(
        next_seen(&mut seen_rx).await,
        Seen::Guild {
            id: 9000000000000002,
            name: "Clippy".into(),
            channels: 5,
        }
    );
    assert_eq!(
        next_seen(&mut seen_rx).await,
        Seen::Message("привет   мир!!".into())
    );
    assert_eq!(
        next_seen(&mut seen_rx).await,
        Seen::Interaction("clippy".into())
    );

    // Cache state after the events.
    assert_eq!(cache.user_id(), Some(UserId::new(9000000000000000)));
    assert_eq!(
        cache.application_id(),
        Some(ApplicationId::new(9000000000000004))
    );
    assert_eq!(cache.guild_count(), 1);
    assert_eq!(
        cache.guild_channels(GuildId::new(9000000000000002)).len(),
        5
    );

    // 4. Server-requested heartbeat (op 1) is answered immediately with the last seq.
    conn.send_json(serde_json::json!({ "op": 1 }));
    let heartbeat = conn.recv_json().await;
    assert_eq!(heartbeat, serde_json::json!({ "op": 1, "d": 4 }));
    conn.send_ack();

    // 5. Scheduled heartbeat; the ACK updates the latency in the cache.
    let heartbeat = conn.recv_json().await;
    assert_eq!(heartbeat, serde_json::json!({ "op": 1, "d": 4 }));
    conn.send_ack();
    let deadline = Instant::now() + Duration::from_secs(2);
    while cache.latency().is_none() {
        assert!(
            Instant::now() < deadline,
            "latency was not updated after HEARTBEAT_ACK"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(cache.latency().unwrap() < 5_000);

    // 6. Graceful shutdown.
    shutdown_tx.send(()).unwrap();
    let result = finish_client(handle, &mut seen_rx, true).await;
    assert!(result.is_ok(), "client failed: {result:?}");
    assert!(
        server
            .accept_timeout(Duration::from_millis(100))
            .await
            .is_none(),
        "client must not reconnect after shutdown"
    );
}

#[tokio::test]
async fn reconnects_and_resumes_with_session_and_resume_url() {
    let mut server = WsServer::start().await;
    let (seen_tx, mut seen_rx) = mpsc::unbounded_channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let client = Client::builder("test-token")
        .gateway(server.url())
        .intents(Intents::GUILDS | Intents::GUILD_MESSAGES)
        .reconnect_base_delay(Duration::from_millis(10))
        .reconnect_max_delay(Duration::from_millis(30))
        .handler(Recorder::new(seen_tx))
        .build()
        .unwrap();
    let handle = tokio::spawn(async move {
        client
            .run_until(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });

    // First connection: IDENTIFY → READY → one message.
    let mut conn = server.accept().await;
    assert_eq!(conn.path, "/ws/bot");
    conn.send_hello(45_000);
    assert_eq!(conn.recv_json().await["op"], 2);
    let resume_url = format!("{}/resume", server.host());
    conn.send_dispatch("READY", 1, ready_payload("sess-A", Some(&resume_url)));
    conn.send_dispatch("MESSAGE_CREATE", 2, message_json("1", "first"));
    assert!(matches!(next_seen(&mut seen_rx).await, Seen::Ready { .. }));
    assert_eq!(next_seen(&mut seen_rx).await, Seen::Message("first".into()));

    // Server closes with a normal code: the client must resume, not identify.
    conn.close_with(1000, "server restart");

    // Second connection goes to resume_gateway_url and sends RESUME.
    let mut conn = server.accept().await;
    assert_eq!(conn.path, "/resume");
    assert_eq!(conn.query, "v=10&encoding=json");
    conn.send_hello(45_000);
    let resume = conn.recv_json().await;
    assert_eq!(resume["op"], 6);
    assert_eq!(
        resume["d"],
        serde_json::json!({ "token": "test-token", "session_id": "sess-A", "seq": 2 })
    );
    conn.send_dispatch("RESUMED", 3, serde_json::json!({}));
    assert_eq!(next_seen(&mut seen_rx).await, Seen::Resumed);
    conn.send_dispatch("MESSAGE_CREATE", 4, message_json("2", "second"));
    assert_eq!(
        next_seen(&mut seen_rx).await,
        Seen::Message("second".into())
    );

    shutdown_tx.send(()).unwrap();
    let result = finish_client(handle, &mut seen_rx, true).await;
    assert!(result.is_ok(), "client failed: {result:?}");
}

#[tokio::test]
async fn op7_reconnects_and_op9_resets_only_when_not_resumable() {
    let mut server = WsServer::start().await;
    let (seen_tx, mut seen_rx) = mpsc::unbounded_channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let client = Client::builder("test-token")
        .gateway(server.url())
        .intents(Intents::GUILDS | Intents::GUILD_MESSAGES)
        .reconnect_base_delay(Duration::from_millis(5))
        .reconnect_max_delay(Duration::from_millis(10))
        .handler(Recorder::new(seen_tx))
        .build()
        .unwrap();
    let handle = tokio::spawn(async move {
        client
            .run_until(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });

    // 1. IDENTIFY, READY, then op 7 (RECONNECT) keeps the session.
    let mut conn = server.accept().await;
    assert_eq!(conn.path, "/ws/bot");
    conn.send_hello(45_000);
    assert_eq!(conn.recv_json().await["op"], 2);
    conn.send_dispatch("READY", 1, ready_payload("sess-B", None));
    assert!(matches!(next_seen(&mut seen_rx).await, Seen::Ready { .. }));
    conn.send_json(serde_json::json!({ "op": 7 }));

    // 2. RESUME, then op 9 with d=false discards the session.
    let mut conn = server.accept().await;
    assert_eq!(conn.path, "/ws/bot");
    conn.send_hello(45_000);
    let resume = conn.recv_json().await;
    assert_eq!(resume["op"], 6);
    assert_eq!(resume["d"]["session_id"], "sess-B");
    assert_eq!(resume["d"]["seq"], 1);
    conn.send_json(serde_json::json!({ "op": 9, "d": false }));

    // 3. A fresh IDENTIFY is sent after the non-resumable invalid session.
    let mut conn = server.accept().await;
    conn.send_hello(45_000);
    let identify = conn.recv_json().await;
    assert_eq!(identify["op"], 2, "expected IDENTIFY after op 9 d=false");
    conn.send_dispatch("READY", 1, ready_payload("sess-C", None));
    match next_seen(&mut seen_rx).await {
        Seen::Ready { session, .. } => assert_eq!(session, "sess-C"),
        other => panic!("unexpected event {other:?}"),
    }
    conn.send_dispatch("MESSAGE_CREATE", 2, message_json("10", "after-identify"));
    assert_eq!(
        next_seen(&mut seen_rx).await,
        Seen::Message("after-identify".into())
    );

    // 4. op 7 → RESUME sess-C with seq 2.
    conn.send_json(serde_json::json!({ "op": 7 }));
    let mut conn = server.accept().await;
    conn.send_hello(45_000);
    let resume = conn.recv_json().await;
    assert_eq!(resume["op"], 6);
    assert_eq!(resume["d"]["session_id"], "sess-C");
    assert_eq!(resume["d"]["seq"], 2);

    // 5. op 9 with d=true is resumable: RESUME again with the same state.
    conn.send_json(serde_json::json!({ "op": 9, "d": true }));
    let mut conn = server.accept().await;
    conn.send_hello(45_000);
    let resume = conn.recv_json().await;
    assert_eq!(resume["op"], 6);
    assert_eq!(resume["d"]["session_id"], "sess-C");
    assert_eq!(resume["d"]["seq"], 2);
    conn.send_dispatch("RESUMED", 3, serde_json::json!({}));
    assert_eq!(next_seen(&mut seen_rx).await, Seen::Resumed);

    shutdown_tx.send(()).unwrap();
    let result = finish_client(handle, &mut seen_rx, true).await;
    assert!(result.is_ok(), "client failed: {result:?}");
}

#[tokio::test]
async fn close_code_4009_resets_session() {
    let mut server = WsServer::start().await;
    let (seen_tx, mut seen_rx) = mpsc::unbounded_channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let client = Client::builder("test-token")
        .gateway(server.url())
        .intents(Intents::GUILDS)
        .reconnect_base_delay(Duration::from_millis(5))
        .reconnect_max_delay(Duration::from_millis(10))
        .handler(Recorder::new(seen_tx))
        .build()
        .unwrap();
    let handle = tokio::spawn(async move {
        client
            .run_until(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });

    let mut conn = server.accept().await;
    conn.send_hello(45_000);
    assert_eq!(conn.recv_json().await["op"], 2);
    conn.send_dispatch("READY", 1, ready_payload("sess-D", None));
    assert!(matches!(next_seen(&mut seen_rx).await, Seen::Ready { .. }));
    conn.send_dispatch("MESSAGE_CREATE", 2, message_json("1", "hi"));
    assert_eq!(next_seen(&mut seen_rx).await, Seen::Message("hi".into()));

    // 4009 SESSION_TIMED_OUT invalidates the session: IDENTIFY is expected next.
    conn.close_with(4009, "Session timed out");

    let mut conn = server.accept().await;
    conn.send_hello(45_000);
    let identify = conn.recv_json().await;
    assert_eq!(identify["op"], 2, "expected IDENTIFY after close code 4009");
    assert!(identify["d"].get("session_id").is_none());
    conn.send_dispatch("READY", 1, ready_payload("sess-E", None));
    match next_seen(&mut seen_rx).await {
        Seen::Ready { session, .. } => assert_eq!(session, "sess-E"),
        other => panic!("unexpected event {other:?}"),
    }

    shutdown_tx.send(()).unwrap();
    let result = finish_client(handle, &mut seen_rx, true).await;
    assert!(result.is_ok(), "client failed: {result:?}");
}

#[tokio::test]
async fn fatal_close_code_stops_the_client() {
    let mut server = WsServer::start().await;
    let (seen_tx, mut seen_rx) = mpsc::unbounded_channel();

    let client = Client::builder("bad-token")
        .gateway(server.url())
        .intents(Intents::GUILDS)
        .reconnect_base_delay(Duration::from_millis(5))
        .reconnect_max_delay(Duration::from_millis(10))
        .handler(Recorder::new(seen_tx))
        .build()
        .unwrap();
    let handle = tokio::spawn(async move { client.run_until(std::future::pending::<()>()).await });

    let mut conn = server.accept().await;
    conn.send_hello(45_000);
    assert_eq!(conn.recv_json().await["op"], 2);
    conn.close_with(4004, "Authentication failed");

    let result = finish_client(handle, &mut seen_rx, false).await;
    match result {
        Err(Error::GatewayClosed { code, reason }) => {
            assert_eq!(code, 4004);
            assert_eq!(reason, "Authentication failed");
        }
        other => panic!("expected a fatal GatewayClosed error, got {other:?}"),
    }
    match next_seen(&mut seen_rx).await {
        Seen::Error(message) => {
            assert!(message.contains("4004"), "error message: {message}");
        }
        other => panic!("expected on_error to be called, got {other:?}"),
    }
    assert!(
        server
            .accept_timeout(Duration::from_millis(150))
            .await
            .is_none(),
        "client must not reconnect after a fatal close code"
    );
}

#[tokio::test]
async fn missed_heartbeat_ack_reconnects_and_resumes() {
    let mut server = WsServer::start().await;
    let (seen_tx, mut seen_rx) = mpsc::unbounded_channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let client = Client::builder("test-token")
        .gateway(server.url())
        .intents(Intents::GUILDS | Intents::GUILD_MESSAGES)
        .reconnect_base_delay(Duration::from_millis(10))
        .reconnect_max_delay(Duration::from_millis(20))
        .handler(Recorder::new(seen_tx))
        .build()
        .unwrap();
    let cache = client.cache().clone();
    let handle = tokio::spawn(async move {
        client
            .run_until(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });

    // First connection: the first heartbeat is never acknowledged.
    let mut conn = server.accept().await;
    conn.send_hello(40);
    assert_eq!(conn.recv_json().await["op"], 2);
    conn.send_dispatch("READY", 5, ready_payload("sess-Z", None));
    assert!(matches!(next_seen(&mut seen_rx).await, Seen::Ready { .. }));
    let heartbeat = conn.recv_json().await;
    assert_eq!(heartbeat, serde_json::json!({ "op": 1, "d": 5 }));
    // Do not ACK: the zombie connection must be dropped and resumed.
    drop(conn);

    let mut conn = server.accept().await;
    conn.send_hello(40);
    let resume = conn.recv_json().await;
    assert_eq!(resume["op"], 6);
    assert_eq!(
        resume["d"],
        serde_json::json!({ "token": "test-token", "session_id": "sess-Z", "seq": 5 })
    );
    conn.send_dispatch("RESUMED", 6, serde_json::json!({}));
    assert_eq!(next_seen(&mut seen_rx).await, Seen::Resumed);

    // Answer heartbeats until the latency shows up in the cache.
    let deadline = Instant::now() + Duration::from_secs(3);
    while cache.latency().is_none() {
        assert!(
            Instant::now() < deadline,
            "latency was not measured after resume"
        );
        if let Some(frame) = conn.recv_json_timeout(Duration::from_millis(100)).await {
            assert_eq!(frame["op"], 1);
            assert_eq!(frame["d"], 6);
            conn.send_ack();
        }
    }

    shutdown_tx.send(()).unwrap();
    let result = finish_client(handle, &mut seen_rx, true).await;
    assert!(result.is_ok(), "client failed: {result:?}");
}

#[tokio::test]
async fn slow_handler_does_not_block_heartbeats_or_reorder_events() {
    let mut server = WsServer::start().await;
    let (seen_tx, mut seen_rx) = mpsc::unbounded_channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let client = Client::builder("test-token")
        .gateway(server.url())
        .intents(Intents::GUILDS | Intents::GUILD_MESSAGES)
        .reconnect_base_delay(Duration::from_millis(5))
        .reconnect_max_delay(Duration::from_millis(10))
        .handler(Recorder::new(seen_tx).with_message_delay(Duration::from_millis(250)))
        .build()
        .unwrap();
    let handle = tokio::spawn(async move {
        client
            .run_until(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });

    let mut conn = server.accept().await;
    conn.send_hello(50);
    assert_eq!(conn.recv_json().await["op"], 2);
    conn.send_dispatch("READY", 1, ready_payload("sess-slow", None));
    assert!(matches!(next_seen(&mut seen_rx).await, Seen::Ready { .. }));

    // A message whose handler takes 250 ms. With a 50 ms heartbeat interval,
    // the gateway task must keep answering heartbeats while the handler sleeps.
    conn.send_dispatch("MESSAGE_CREATE", 2, message_json("1", "slow"));
    let started = Instant::now();
    let mut heartbeats_during_slow_handler = 0usize;
    let mut got_slow = false;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !got_slow {
        assert!(Instant::now() < deadline, "slow message was never handled");
        while let Ok(seen) = seen_rx.try_recv() {
            match seen {
                Seen::Message(text) => {
                    assert_eq!(text, "slow");
                    got_slow = true;
                }
                other => panic!("unexpected event {other:?}"),
            }
        }
        if got_slow {
            break;
        }
        if let Some(frame) = conn.recv_json_timeout(Duration::from_millis(5)).await {
            assert_eq!(frame["op"], 1, "unexpected client frame: {frame}");
            assert_eq!(frame["d"], 2);
            conn.send_ack();
            heartbeats_during_slow_handler += 1;
        }
    }
    let slow_elapsed = started.elapsed();
    assert!(
        slow_elapsed >= Duration::from_millis(240),
        "handler delay was not applied: {slow_elapsed:?}"
    );
    assert!(
        heartbeats_during_slow_handler >= 2,
        "heartbeats were blocked by the slow handler: {heartbeats_during_slow_handler}"
    );

    // The next message is handled right after the slow one, in order.
    conn.send_dispatch("MESSAGE_CREATE", 3, message_json("2", "fast"));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(seen) = seen_rx.try_recv() {
            match seen {
                Seen::Message(text) => {
                    assert_eq!(text, "fast");
                    shutdown_tx.send(()).unwrap();
                    let result = finish_client(handle, &mut seen_rx, true).await;
                    assert!(result.is_ok(), "client failed: {result:?}");
                    assert!(
                        server
                            .accept_timeout(Duration::from_millis(80))
                            .await
                            .is_none(),
                        "client must not reconnect while the handler is slow"
                    );
                    return;
                }
                other => panic!("unexpected event {other:?}"),
            }
        }
        assert!(
            Instant::now() < deadline,
            "second message was never handled"
        );
        if let Some(frame) = conn.recv_json_timeout(Duration::from_millis(5)).await {
            assert_eq!(frame["op"], 1);
            conn.send_ack();
        }
    }
}

#[tokio::test]
async fn fetches_gateway_url_from_rest_when_not_overridden() {
    let mut ws_server = WsServer::start().await;
    let gateway_bot = format!(
        r#"{{"url":"{}/ws/bot","shards":1,"session_start_limit":{{"total":1000,"remaining":1000,"reset_after":86400000,"max_concurrency":1}}}}"#,
        ws_server.host()
    );
    let http_server = MockHttpServer::start(vec![MockResponse::ok(gateway_bot)]).await;

    let (seen_tx, mut seen_rx) = mpsc::unbounded_channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let client = Client::builder("rest-token")
        .base_url(http_server.base_url())
        .handler(Recorder::new(seen_tx))
        .build()
        .unwrap();
    let handle = tokio::spawn(async move {
        client
            .run_until(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });

    let mut conn = ws_server.accept().await;
    assert_eq!(conn.path, "/ws/bot");
    assert_eq!(conn.query, "v=10&encoding=json");

    // The REST call that discovered the gateway URL.
    let requests = http_server.take_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, "GET");
    assert_eq!(requests[0].path, "/api/bot/v10/gateway/bot");
    assert_eq!(requests[0].header("authorization"), Some("Bot rest-token"));

    // Default builder settings: Intents::DEFAULT, no shard, no presence, no large_threshold.
    conn.send_hello(45_000);
    let identify = conn.recv_json().await;
    assert_eq!(identify["op"], 2);
    let data = &identify["d"];
    assert_eq!(data["token"], "rest-token");
    assert_eq!(data["intents"], Intents::DEFAULT.bits());
    assert!(data.get("shard").is_none());
    assert!(data.get("presence").is_none());
    assert!(data.get("large_threshold").is_none());
    assert_eq!(data["properties"]["browser"], "lolka-rs");

    conn.send_dispatch("READY", 1, ready_payload("sess-rest", None));
    match next_seen(&mut seen_rx).await {
        Seen::Ready { session, .. } => assert_eq!(session, "sess-rest"),
        other => panic!("unexpected event {other:?}"),
    }

    shutdown_tx.send(()).unwrap();
    let result = finish_client(handle, &mut seen_rx, true).await;
    assert!(result.is_ok(), "client failed: {result:?}");
}

#[test]
fn guild_snapshot_eviction_removes_channels() {
    for limits in [
        lolka::CacheLimits {
            max_guilds: Some(0),
            ttl: None,
        },
        lolka::CacheLimits {
            max_guilds: None,
            ttl: Some(Duration::ZERO),
        },
    ] {
        let cache = Cache::with_limits(limits);
        cache.update(&Event::from_dispatch("GUILD_CREATE", GUILD_CREATE.as_bytes()).unwrap());
        assert_eq!((cache.guild_count(), cache.channel_count()), (0, 0));
    }
}
struct Slow(tokio::sync::mpsc::UnboundedSender<u64>);
#[async_trait]
impl EventHandler for Slow {
    async fn message_create(&self, _: &Context, m: &Message) {
        self.0.send(m.id.get()).unwrap();
        if m.id.get() == 1 {
            std::future::pending::<()>().await
        }
    }
}
#[tokio::test]
async fn concurrent_dispatch_and_bounded_shutdown() {
    let mut server = WsServer::start().await;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (stop, signal) = oneshot::channel();
    let client = Client::builder("test")
        .gateway(server.url())
        .handler(Slow(tx))
        .dispatch(lolka::DispatchOptions {
            mode: lolka::DispatchMode::Concurrent { limit: 2 },
            shutdown_timeout: Duration::from_millis(80),
            ..Default::default()
        })
        .build()
        .unwrap();
    let task = tokio::spawn(client.run_until(async { signal.await.unwrap() }));
    let mut conn = server.accept().await;
    conn.send_hello(30000);
    conn.recv_json().await;
    conn.send_dispatch("READY", 1, ready_payload("abc", None));
    conn.send_dispatch("MESSAGE_CREATE", 2, message_json("1", "block"));
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .unwrap(),
        Some(1)
    );
    conn.send_dispatch("MESSAGE_CREATE", 3, message_json("2", "fast"));
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .unwrap(),
        Some(2)
    );
    stop.send(()).unwrap();
    let result = tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(result,Err(Error::Gateway(s)) if s.contains("deadline")));
}

#[tokio::test]
async fn overflow_does_not_wait_forever_for_a_stalled_handler() {
    use std::sync::atomic::Ordering;
    let mut server = WsServer::start().await;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let client = Client::builder("test")
        .gateway(server.url())
        .handler(Slow(tx))
        .dispatch(lolka::DispatchOptions {
            capacity: 1,
            shutdown_timeout: Duration::from_millis(80),
            ..Default::default()
        })
        .build()
        .unwrap();
    let metrics = client.metrics();
    let task = tokio::spawn(client.run_until(std::future::pending()));
    let mut conn = server.accept().await;
    conn.send_hello(30000);
    conn.recv_json().await;
    conn.send_dispatch("MESSAGE_CREATE", 1, message_json("1", "block"));
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .unwrap(),
        Some(1)
    );
    conn.send_dispatch("MESSAGE_CREATE", 2, message_json("2", "queued"));
    conn.send_dispatch("MESSAGE_CREATE", 3, message_json("3", "overflow"));
    let result = tokio::time::timeout(Duration::from_secs(3), task)
        .await
        .unwrap()
        .unwrap();
    assert!(result.is_err());
    assert_eq!(metrics.high_water.load(Ordering::Relaxed), 1);
    assert_eq!(metrics.overflow.load(Ordering::Relaxed), 1);
}
