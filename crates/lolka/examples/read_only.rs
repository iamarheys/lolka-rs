//! Read-only smoke test. Never prints credentials, identity or message content.
use lolka::Rest;
use std::time::{Duration, Instant};

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    let _ = dotenvy::from_path(".env");
    let token = std::env::var("LOLKA_TOKEN").map_err(|_| "missing LOLKA_TOKEN")?;
    let rest = Rest::builder(token.trim())
        .timeout(Some(Duration::from_secs(12)))
        .max_retries(0)
        .max_rate_limit_retries(0)
        .build()
        .map_err(|_| "invalid config")?;
    let mut ok = true;
    macro_rules! check {
        ($path:literal,$call:expr,$validate:expr) => {{
            let start = Instant::now();
            let status = match $call.await {
                Ok(value) if ($validate)(&value) => "OK".to_string(),
                Ok(_) => "unexpected response".to_string(),
                Err(lolka::Error::Http(e)) => format!(
                    "transport error (timeout={}, connect={})",
                    e.is_timeout(),
                    e.is_connect()
                ),
                Err(e) => e
                    .as_api_error()
                    .map(|a| format!("HTTP {}", a.status))
                    .unwrap_or_else(|| "decode failure".to_owned()),
            };
            println!(
                "GET {} {} {} ms",
                $path,
                status,
                start.elapsed().as_millis()
            );
            ok &= status == "OK";
        }};
    }
    check!("/users/@me", rest.current_user(), |x: &lolka::User| x
        .id
        .get()
        != 0);
    check!(
        "/oauth2/applications/@me",
        rest.current_application(),
        |x: &lolka::Application| x.id.get() != 0
    );
    check!(
        "/gateway/bot",
        rest.gateway_bot(),
        |x: &lolka::GatewayBot| x.url.starts_with("wss://")
    );
    if ok {
        Ok(())
    } else {
        Err("one or more checks failed")
    }
}
