//! Repeatable loopback-only load scenario. No credentials required.
use futures_util::{stream, StreamExt};
use lolka::{
    prelude::*,
    testing::{MockHttpServer, MockResponse, WsServer},
    DispatchMode, DispatchOptions,
};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::sync::Notify;

const EVENTS: u64 = 20000;
const REQUESTS: usize = 1000;
struct Counter {
    received: AtomicU64,
    lanes: [AtomicU64; 16],
    finished: Arc<Notify>,
}
#[async_trait]
impl EventHandler for Counter {
    async fn message_create(&self, _: &Context, m: &Message) {
        let id = m.id.get();
        let lane = m.guild_id.unwrap().get() - 1;
        let expected = self.lanes[lane as usize].fetch_add(1, Ordering::Relaxed) * 16 + lane + 1;
        assert_eq!(id, expected, "missing or reordered event");
        if self.received.fetch_add(1, Ordering::Relaxed) + 1 == EVENTS {
            self.finished.notify_one()
        }
    }
}
async fn scenario() -> Result<()> {
    let mut ws = WsServer::start().await;
    let finished = Arc::new(Notify::new());
    let handler = Counter {
        received: AtomicU64::new(0),
        lanes: Default::default(),
        finished: finished.clone(),
    };
    let client = Client::builder("local")
        .gateway(ws.url())
        .handler(handler)
        .dispatch(DispatchOptions {
            capacity: 4096,
            mode: DispatchMode::PerGuild { limit: 16 },
            ..Default::default()
        })
        .build()?;
    let metrics = client.metrics();
    let task = tokio::spawn(client.run_until(async move { finished.notified().await }));
    let mut conn = ws.accept().await;
    conn.send_hello(60000);
    assert_eq!(conn.recv_json().await["op"], 2);
    let start = Instant::now();
    for id in 1..=EVENTS {
        conn.send_dispatch(
            "MESSAGE_CREATE",
            id,
            serde_json::json!({
                "id":id.to_string(),"guild_id":((id-1)%16+1).to_string(),"channel_id":"17",
                "author":{"id":"99","username":"load"},"content":"loopback"
            }),
        );
        if id % 128 == 0 {
            tokio::task::yield_now().await
        }
    }
    task.await.unwrap()?;
    let elapsed = start.elapsed().as_secs_f64();
    let overflow = metrics.overflow.load(Ordering::Relaxed);
    assert_eq!(overflow, 0);
    println!(
        "Gateway {EVENTS} events, {:.0}/s, queue peak {}, overflow {overflow}",
        EVENTS as f64 / elapsed,
        metrics.high_water.load(Ordering::Relaxed)
    );
    let server = MockHttpServer::start(
        (0..REQUESTS)
            .map(|_| MockResponse::ok(r#"{"id":"123","username":"load"}"#))
            .collect(),
    )
    .await;
    let rest = Rest::builder("local")
        .base_url(server.base_url())
        .max_in_flight(16)
        .max_retries(0)
        .build()?;
    let start = Instant::now();
    let mut times = stream::iter(0..REQUESTS)
        .map(|_| async {
            let now = Instant::now();
            assert_eq!(rest.current_user().await.unwrap().id.get(), 123);
            now.elapsed().as_micros()
        })
        .buffer_unordered(32)
        .collect::<Vec<_>>()
        .await;
    let elapsed = start.elapsed().as_secs_f64();
    times.sort_unstable();
    assert_eq!(rest.metrics(), (REQUESTS as u64, 0));
    assert_eq!(server.remaining(), 0);
    println!(
        "REST {REQUESTS} requests, {:.0}/s, p50 {} us, p95 {} us, p99 {} us, no retries",
        REQUESTS as f64 / elapsed,
        times[499],
        times[949],
        times[989]
    );
    Ok(())
}
#[tokio::main]
async fn main() -> Result<()> {
    tokio::time::timeout(Duration::from_secs(60), scenario())
        .await
        .expect("load deadline")
}
