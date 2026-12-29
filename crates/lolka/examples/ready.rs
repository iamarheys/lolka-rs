//! Open one Gateway session without subscribing to guild or message data.
use lolka::prelude::*;
use std::{sync::Arc, time::Duration};
use tokio::sync::Notify;
struct Probe(Arc<Notify>);
#[async_trait]
impl EventHandler for Probe {
    async fn ready(&self, _: &Context, _: &Ready) {
        self.0.notify_one();
    }
}
#[tokio::main]
async fn main() -> std::result::Result<(), &'static str> {
    let _ = dotenvy::from_path(".env");
    let token = std::env::var("LOLKA_TOKEN").map_err(|_| "missing LOLKA_TOKEN")?;
    let ready = Arc::new(Notify::new());
    let client = Client::builder(token.trim())
        .intents(Intents::NONE)
        .handler(Probe(ready.clone()))
        .reconnect_base_delay(Duration::from_secs(30))
        .build()
        .map_err(|_| "invalid config")?;
    let received = std::sync::atomic::AtomicBool::new(false);
    tokio::time::timeout(
        Duration::from_secs(18),
        client.run_until(async {
            tokio::time::timeout(Duration::from_secs(12), ready.notified())
                .await
                .map(|_| received.store(true, std::sync::atomic::Ordering::Relaxed))
                .ok();
        }),
    )
    .await
    .map_err(|_| "gateway timeout")?
    .map_err(|_| "gateway failed")?;
    if !received.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("no READY received");
    }
    println!("Gateway READY and graceful shutdown OK");
    Ok(())
}
