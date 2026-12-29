//! Asynchronous REST client for the Lolka Bot API v10.
//!
//! The client is cheap to clone (it is an `Arc` internally), uses HTTP/2 with
//! connection pooling via `reqwest`, SIMD-accelerated JSON via `sonic-rs`, a
//! client-side rate limiter and automatic retries for `429`, `5xx` and
//! connection failures.

mod endpoints;
pub mod ratelimit;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use reqwest::header::{HeaderMap, AUTHORIZATION, CONTENT_TYPE, RETRY_AFTER};
use reqwest::{Client, Method, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, Error, Result};
use ratelimit::{RateLimiter, Reservation};

pub use ratelimit::route_key;

/// Default Lolka Bot API base (without the `/v10` suffix).
pub const DEFAULT_API_BASE: &str = "https://lolka.app/api/bot";
/// The Bot API version used by this crate.
pub const API_VERSION: u32 = 10;
/// Default `User-Agent` header.
pub const DEFAULT_USER_AGENT: &str = concat!(
    "LolkaBot (https://lolka.app, lolka-rs/",
    env!("CARGO_PKG_VERSION"),
    ")"
);

struct RestInner {
    token: String,
    auth_header: String,
    base_url: String,
    http: Client,
    user_agent: String,
    policy: RetryPolicy,
    max_retries: u32,
    max_rate_limit_retries: u32,
    retry_base_delay: Duration,
    retry_max_delay: Duration,
    rate_limit_margin: Duration,
    rate_limiter: RateLimiter,
    permits: Option<tokio::sync::Semaphore>,
    attempts: std::sync::atomic::AtomicU64,
    retries: std::sync::atomic::AtomicU64,
}

impl RestInner {
    fn backoff(&self, attempt: u32) -> Duration {
        let exponent = attempt.saturating_sub(1).min(16);
        let factor = 1u64.checked_shl(exponent).unwrap_or(u64::MAX);
        let base = self.retry_base_delay.as_millis() as u64;
        let max = self.retry_max_delay.as_millis() as u64;
        let raw = base.saturating_mul(factor).min(max);
        let jitter = if raw > 0 {
            fastrand::u64(0..=(raw / 4).max(1))
        } else {
            0
        };
        Duration::from_millis(raw + jitter)
    }
}

/// Builder for [`Rest`].
pub struct RestBuilder {
    token: String,
    api_base: String,
    api_version: u32,
    base_url: Option<String>,
    user_agent: String,
    policy: RetryPolicy,
    max_retries: u32,
    max_rate_limit_retries: u32,
    retry_base_delay: Duration,
    retry_max_delay: Duration,
    rate_limit_margin: Duration,
    limit: Option<usize>,
    timeout: Option<Duration>,
    connect_timeout: Option<Duration>,
    http_client: Option<Client>,
}

impl RestBuilder {
    /// Create a builder with sensible defaults.
    ///
    /// The API base defaults to the `LOLKA_API_BASE` environment variable or
    /// `https://lolka.app/api/bot`.
    pub fn new(token: impl Into<String>) -> Self {
        let api_base = std::env::var("LOLKA_API_BASE")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_API_BASE.to_string());
        Self {
            token: token.into(),
            api_base,
            api_version: API_VERSION,
            base_url: None,
            user_agent: DEFAULT_USER_AGENT.to_string(),
            max_retries: 3,
            policy: RetryPolicy::default(),
            limit: None,
            max_rate_limit_retries: 10,
            retry_base_delay: Duration::from_millis(300),
            retry_max_delay: Duration::from_secs(5),
            rate_limit_margin: Duration::from_millis(2),
            timeout: Some(Duration::from_secs(60)),
            connect_timeout: Some(Duration::from_secs(10)),
            http_client: None,
        }
    }

    /// Set the API base without version (`https://lolka.app/api/bot`).
    pub fn api_base(mut self, api_base: impl Into<String>) -> Self {
        self.api_base = api_base.into();
        self
    }

    /// Set the API version appended to the base (`/v10`).
    pub fn api_version(mut self, version: u32) -> Self {
        self.api_version = version;
        self
    }

    /// Set the full base URL (for example `http://127.0.0.1:8080/api/bot/v10`).
    ///
    /// This overrides `api_base` and `api_version`.
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Set the `User-Agent` header.
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = user_agent.into();
        self
    }

    /// Maximum number of retries for `5xx` responses and connection failures.
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// Maximum number of retries after `429 Too Many Requests` responses.
    pub fn max_rate_limit_retries(mut self, max_retries: u32) -> Self {
        self.max_rate_limit_retries = max_retries;
        self
    }

    /// Base delay of the exponential backoff.
    pub fn retry_base_delay(mut self, delay: Duration) -> Self {
        self.retry_base_delay = delay;
        self
    }

    /// Maximum delay of the exponential backoff.
    pub fn retry_max_delay(mut self, delay: Duration) -> Self {
        self.retry_max_delay = delay;
        self
    }

    /// Safety margin added after a rate-limit reset before retrying.
    ///
    /// The default is 2 ms. Headers are measured when the response arrives,
    /// so the local deadline is already slightly later than the server's;
    /// a large extra cushion only adds avoidable latency.
    pub fn rate_limit_margin(mut self, margin: Duration) -> Self {
        self.rate_limit_margin = margin;
        self
    }

    /// Request timeout (`None` disables it).
    pub fn timeout(mut self, timeout: Option<Duration>) -> Self {
        self.timeout = timeout;
        self
    }

    /// Connect timeout (`None` disables it).
    pub fn connect_timeout(mut self, timeout: Option<Duration>) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Use a pre-built `reqwest::Client`.
    pub fn http_client(mut self, client: Client) -> Self {
        self.http_client = Some(client);
        self
    }

    /// Build the REST client.
    pub fn build(self) -> Result<Rest> {
        let token = self.token.trim().to_string();
        if token.is_empty() {
            return Err(Error::InvalidToken);
        }
        let base_url = self.base_url.unwrap_or_else(|| {
            format!(
                "{}/v{}",
                self.api_base.trim_end_matches('/'),
                self.api_version
            )
        });
        let http = match self.http_client {
            Some(client) => client,
            None => {
                let mut builder = Client::builder()
                    .user_agent(self.user_agent.clone())
                    .tcp_nodelay(true)
                    .pool_idle_timeout(Duration::from_secs(90))
                    // Keep NAT/firewall middleboxes from silently dropping an
                    // idle connection and making the next request pay a fresh
                    // TLS/TCP handshake.
                    .tcp_keepalive(Duration::from_secs(60))
                    // Grow HTTP/2 flow-control windows to the link and keep
                    // idle connections healthy; ignored on HTTP/1.1 servers.
                    .http2_adaptive_window(true)
                    .http2_keep_alive_interval(Duration::from_secs(30))
                    .http2_keep_alive_timeout(Duration::from_secs(10))
                    .http2_keep_alive_while_idle(true);
                if let Some(timeout) = self.timeout {
                    builder = builder.timeout(timeout);
                }
                if let Some(timeout) = self.connect_timeout {
                    builder = builder.connect_timeout(timeout);
                }
                builder.build()?
            }
        };
        let auth_header = format!("Bot {token}");
        Ok(Rest {
            inner: Arc::new(RestInner {
                token,
                auth_header,
                base_url,
                http,
                user_agent: self.user_agent,
                max_retries: self.max_retries,
                policy: self.policy,
                permits: self.limit.map(tokio::sync::Semaphore::new),
                attempts: Default::default(),
                retries: Default::default(),
                max_rate_limit_retries: self.max_rate_limit_retries,
                retry_base_delay: self.retry_base_delay,
                retry_max_delay: self.retry_max_delay,
                rate_limit_margin: self.rate_limit_margin,
                rate_limiter: RateLimiter::new(),
            }),
        })
    }
}

/// A cloneable, thread-safe REST client.
#[derive(Clone)]
pub struct Rest {
    inner: Arc<RestInner>,
}

impl Rest {
    /// Create a REST client with default settings.
    ///
    /// # Panics
    /// Panics if the underlying HTTP client cannot be initialized. Use
    /// [`Rest::builder`] with `.build()` for a fallible constructor.
    pub fn new(token: impl Into<String>) -> Self {
        Self::builder(token)
            .build()
            .expect("failed to build HTTP client")
    }

    /// Start configuring a REST client.
    pub fn builder(token: impl Into<String>) -> RestBuilder {
        RestBuilder::new(token)
    }

    /// The bot token used by this client.
    pub fn token(&self) -> &str {
        &self.inner.token
    }

    /// The full API base URL including the version suffix.
    pub fn base_url(&self) -> &str {
        &self.inner.base_url
    }

    /// The configured `User-Agent`.
    pub fn user_agent(&self) -> &str {
        &self.inner.user_agent
    }

    /// The underlying `reqwest` client.
    pub fn http(&self) -> &Client {
        &self.inner.http
    }

    /// The rate limiter used by this client.
    pub fn rate_limiter(&self) -> &RateLimiter {
        &self.inner.rate_limiter
    }

    /// Send a raw request and return the response body.
    pub(crate) async fn send_raw(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&[u8]>,
        auth: bool,
    ) -> Result<Bytes> {
        let inner = &self.inner;
        let key = ratelimit::route_key(method.as_str(), path);
        let url = format!("{}{}", inner.base_url, path);
        // Copy arbitrary request bytes into a ref-counted `Bytes` once. Clones
        // for individual retry attempts are then O(1) instead of duplicating
        // the whole JSON body.
        let body = body.map(Bytes::copy_from_slice);
        let mut attempt: u32 = 0;
        let mut rate_limit_retries: u32 = 0;

        loop {
            // Recheck rate limits after waiting for a concurrency permit.
            let permit = loop {
                let permit = match &inner.permits {
                    Some(p) => Some(p.acquire().await.expect("private semaphore")),
                    None => None,
                };
                match inner.rate_limiter.reserve(&key) {
                    Reservation::Ready => break permit,
                    Reservation::Wait(wait) => {
                        drop(permit);
                        tokio::time::sleep(wait + inner.rate_limit_margin).await;
                    }
                }
            };
            inner
                .attempts
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if attempt > 0 || rate_limit_retries > 0 {
                inner
                    .retries
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            let mut request = inner.http.request(method.clone(), &url);
            if auth {
                request = request.header(AUTHORIZATION, inner.auth_header.as_str());
            }
            if !query.is_empty() {
                request = request.query(query);
            }
            if let Some(body) = &body {
                request = request
                    .header(CONTENT_TYPE, "application/json")
                    .body(body.clone());
            }

            let response = match request.send().await {
                Ok(response) => response,
                Err(error) => {
                    // Only retry when the connection could not be established:
                    // the request was definitely not processed in that case.
                    if inner.policy != RetryPolicy::Never
                        && error.is_connect()
                        && attempt < inner.max_retries
                    {
                        attempt += 1;
                        let delay = inner.backoff(attempt);
                        tracing::warn!(%method, %path, attempt, ?delay, error = %error, "REST connection error, retrying");
                        drop(permit);
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    return Err(Error::Http(error));
                }
            };

            let status = response.status();
            // Read only the headers we need straight from the response. A
            // `HeaderMap::clone()` per request is surprisingly costly and
            // completely unnecessary.
            let header_retry = response
                .headers()
                .get(RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse::<f64>().ok());
            update_rate_limiter(inner, &key, response.headers());

            if status == StatusCode::TOO_MANY_REQUESTS {
                let bytes = response.bytes().await.unwrap_or_default();
                let (retry_after, global) = parse_rate_limit_body(&bytes, header_retry);
                let delay = Duration::from_secs_f64(retry_after.clamp(0.0, 900.0));
                inner.rate_limiter.penalize(&key, delay, global);
                rate_limit_retries += 1;
                if rate_limit_retries > inner.max_rate_limit_retries {
                    return Err(Error::Api(ApiError::from_body(status.as_u16(), &bytes)));
                }
                tracing::warn!(%method, %path, ?delay, global, "rate limited (429), waiting");
                drop(permit);
                tokio::time::sleep(delay + inner.rate_limit_margin).await;
                continue;
            }

            if (inner.policy == RetryPolicy::Always
                || (inner.policy == RetryPolicy::IdempotentOnly
                    && matches!(
                        method,
                        Method::GET
                            | Method::HEAD
                            | Method::OPTIONS
                            | Method::PUT
                            | Method::DELETE
                            | Method::TRACE
                    )))
                && is_retryable_status(status)
                && attempt < inner.max_retries
            {
                attempt += 1;
                let delay = inner.backoff(attempt);
                tracing::warn!(%method, %path, attempt, ?delay, status = status.as_u16(), "REST server error, retrying");
                // Drain the body so that the connection can be reused.
                let _ = response.bytes().await;
                drop(permit);
                tokio::time::sleep(delay).await;
                continue;
            }

            let bytes = response.bytes().await?;
            if status.is_success() {
                return Ok(bytes);
            }
            return Err(Error::Api(ApiError::from_body(status.as_u16(), &bytes)));
        }
    }

    pub(crate) async fn request_json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&[u8]>,
        auth: bool,
    ) -> Result<T> {
        let bytes = self.send_raw(method, path, query, body, auth).await?;
        if bytes.is_empty() {
            return Err(Error::UnexpectedResponse(format!(
                "expected a JSON body from {path}, got an empty response"
            )));
        }
        sonic_rs::from_slice(&bytes).map_err(Error::from)
    }

    pub(crate) async fn request_empty(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&[u8]>,
        auth: bool,
    ) -> Result<()> {
        self.send_raw(method, path, query, body, auth)
            .await
            .map(|_| ())
    }
}

/// Serialize a request body with `sonic-rs`.
pub(crate) fn to_body<T: Serialize + ?Sized>(body: &T) -> Result<Vec<u8>> {
    sonic_rs::to_vec(body).map_err(Error::from)
}

fn is_retryable_status(status: StatusCode) -> bool {
    matches!(status.as_u16(), 500 | 502 | 503 | 504 | 524)
}

fn update_rate_limiter(inner: &RestInner, key: &str, headers: &HeaderMap) {
    let remaining = headers
        .get("x-ratelimit-remaining")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u32>().ok());
    let reset_after = headers
        .get("x-ratelimit-reset-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<f64>().ok())
        .map(|seconds| Duration::from_secs_f64(seconds.max(0.0)))
        .or_else(|| {
            headers
                .get("x-ratelimit-reset")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse::<f64>().ok())
                .map(|reset_at| {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|duration| duration.as_secs_f64())
                        .unwrap_or(0.0);
                    Duration::from_secs_f64((reset_at - now).max(0.0))
                })
        });
    let global = headers
        .get("x-ratelimit-global")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
        || headers
            .get("x-ratelimit-scope")
            .and_then(|value| value.to_str().ok())
            .map(|value| value.eq_ignore_ascii_case("global"))
            .unwrap_or(false);

    if remaining.is_some() || reset_after.is_some() {
        inner
            .rate_limiter
            .update(key, remaining, reset_after, global);
    }
}

#[derive(Deserialize)]
struct RateLimitBody {
    #[serde(default)]
    retry_after: Option<f64>,
    #[serde(default)]
    global: Option<bool>,
}

fn parse_rate_limit_body(body: &[u8], header_retry: Option<f64>) -> (f64, bool) {
    match sonic_rs::from_slice::<RateLimitBody>(body) {
        Ok(parsed) => (
            parsed.retry_after.or(header_retry).unwrap_or(1.0),
            parsed.global.unwrap_or(false),
        ),
        Err(_) => (header_retry.unwrap_or(1.0), false),
    }
}

/// Characters that are not allowed raw in a single URL path segment.
///
/// RFC 3986 unreserved characters (`A-Z a-z 0-9 - . _ ~`) are kept as-is so
/// typical webhook/interaction tokens stay readable; everything else (including
/// `/`, `%`, `+`, `?`, `#`, spaces and non-ASCII) is percent-encoded.
const PATH_SEGMENT_ENCODE_SET: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// Percent-encode a value so it can be used as a single URL path segment.
pub fn encode_path_segment(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, PATH_SEGMENT_ENCODE_SET).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_segment_encoding() {
        assert_eq!(encode_path_segment("abc-123_x.y~z"), "abc-123_x.y~z");
        assert_eq!(encode_path_segment("a b/c+d"), "a%20b%2Fc%2Bd");
        assert_eq!(encode_path_segment("A.B-C_D"), "A.B-C_D");
        assert_eq!(encode_path_segment("имя"), "%D0%B8%D0%BC%D1%8F");
        assert_eq!(encode_path_segment("🔥"), "%F0%9F%94%A5");
    }
}

/// Whether to repeat a request after an ambiguous server failure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RetryPolicy {
    /// Disable transport and server retries. Explicit 429 limits are separate.
    Never,
    /// Only replay idempotent methods on server errors.
    #[default]
    IdempotentOnly,
    /// Also replay POST and PATCH. May create duplicates.
    Always,
}
impl RestBuilder {
    /// Set server failure policy.
    pub fn retry_policy(mut self, policy: RetryPolicy) -> Self {
        self.policy = policy;
        self
    }
    /// Limit simultaneous requests across clones, including body reads.
    pub fn max_in_flight(mut self, n: usize) -> Self {
        self.limit = Some(n.clamp(1, tokio::sync::Semaphore::MAX_PERMITS));
        self
    }
}
impl Rest {
    /// Total HTTP attempts and retries across clones.
    pub fn metrics(&self) -> (u64, u64) {
        use std::sync::atomic::Ordering::Relaxed;
        (
            self.inner.attempts.load(Relaxed),
            self.inner.retries.load(Relaxed),
        )
    }
}
