//! Client-side rate limiting: per-route buckets, a global pause and retries.
//!
//! Lolka may or may not send Discord-style rate limit headers. When they are
//! present we honour them proactively; when they are absent the limiter stays
//! out of the way and only reacts to `429 Too Many Requests` responses
//! (`retry_after` in seconds).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

#[derive(Debug, Clone, Copy)]
struct Bucket {
    /// Remaining requests, if the server told us about them.
    remaining: Option<u32>,
    /// When the bucket resets.
    reset_at: Instant,
}

#[derive(Debug, Default)]
struct State {
    global_until: Option<Instant>,
    buckets: HashMap<String, Bucket>,
}

/// The outcome of trying to reserve a request slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reservation {
    /// The request may be sent right now.
    Ready,
    /// The request has to wait for the given duration first.
    Wait(Duration),
}

/// Thread-safe rate limiter shared by all clones of a REST client.
#[derive(Debug, Default)]
pub struct RateLimiter {
    state: Mutex<State>,
}

impl RateLimiter {
    /// Create a fresh rate limiter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Try to reserve a slot for the route `key`.
    ///
    /// When `Reservation::Ready` is returned the caller may send the request
    /// immediately; otherwise it should sleep for the returned duration and
    /// try again.
    pub fn reserve(&self, key: &str) -> Reservation {
        let mut state = self.state.lock();
        let now = Instant::now();
        let mut wait: Option<Duration> = None;

        if let Some(until) = state.global_until {
            if until > now {
                wait = Some(until - now);
            } else {
                state.global_until = None;
            }
        }

        if let Some(bucket) = state.buckets.get(key) {
            if bucket.remaining == Some(0) {
                if bucket.reset_at > now {
                    let bucket_wait = bucket.reset_at - now;
                    wait = Some(wait.map_or(bucket_wait, |current| current.max(bucket_wait)));
                } else {
                    // The window has passed; forget that it was exhausted.
                    if let Some(bucket) = state.buckets.get_mut(key) {
                        bucket.remaining = None;
                    }
                }
            }
        }

        if let Some(wait) = wait {
            return Reservation::Wait(wait);
        }

        if let Some(bucket) = state.buckets.get_mut(key) {
            if let Some(remaining) = bucket.remaining.as_mut() {
                *remaining = remaining.saturating_sub(1);
            }
        }
        Reservation::Ready
    }

    /// Update the bucket for `key` from response headers.
    pub fn update(
        &self,
        key: &str,
        remaining: Option<u32>,
        reset_after: Option<Duration>,
        global: bool,
    ) {
        let now = Instant::now();
        let mut state = self.state.lock();
        if let Some(delay) = reset_after {
            if global {
                let until = now + delay;
                state.global_until = Some(
                    state
                        .global_until
                        .map_or(until, |current| current.max(until)),
                );
            }
            if let Some(remaining) = remaining {
                let bucket = state.buckets.entry(key.to_string()).or_insert(Bucket {
                    remaining: None,
                    reset_at: now,
                });
                bucket.remaining = Some(remaining);
                let until = now + delay;
                if until > bucket.reset_at || bucket.remaining.is_none() {
                    bucket.reset_at = until;
                }
            }
        } else if global {
            if let Some(remaining) = remaining {
                let bucket = state.buckets.entry(key.to_string()).or_insert(Bucket {
                    remaining: None,
                    reset_at: now,
                });
                bucket.remaining = Some(remaining);
            }
        }
    }

    /// Apply a `429` penalty: pause the route (or everything) for `delay`.
    pub fn penalize(&self, key: &str, delay: Duration, global: bool) {
        let until = Instant::now() + delay;
        let mut state = self.state.lock();
        if global {
            state.global_until = Some(
                state
                    .global_until
                    .map_or(until, |current| current.max(until)),
            );
        } else {
            let bucket = state.buckets.entry(key.to_string()).or_insert(Bucket {
                remaining: Some(0),
                reset_at: until,
            });
            bucket.remaining = Some(0);
            bucket.reset_at = bucket.reset_at.max(until);
        }
    }

    /// Forget all buckets and the global pause (used by tests).
    pub fn reset(&self) {
        let mut state = self.state.lock();
        state.global_until = None;
        state.buckets.clear();
    }
}

/// Normalize a request path into a rate limit bucket key.
///
/// Numeric snowflakes are replaced by `:id` so that all requests of the same
/// endpoint shape share a bucket. `@me` and `@original` are preserved.
pub fn route_key(method: &str, path: &str) -> String {
    let mut key = String::with_capacity(method.len() + path.len() + 1);
    key.push_str(method);
    key.push(' ');
    let mut first = true;
    for segment in path.split('/') {
        if !first {
            key.push('/');
        }
        first = false;
        if !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_digit()) {
            key.push_str(":id");
        } else {
            key.push_str(segment);
        }
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_key_normalizes_ids() {
        assert_eq!(
            route_key("POST", "/channels/123456789/messages"),
            "POST /channels/:id/messages"
        );
        assert_eq!(
            route_key("PATCH", "/channels/123/messages/456"),
            "PATCH /channels/:id/messages/:id"
        );
        assert_eq!(
            route_key("GET", "/webhooks/1234567890123456/token/messages/@original"),
            "GET /webhooks/:id/token/messages/@original"
        );
    }

    #[test]
    fn exhausted_bucket_blocks_until_reset() {
        let limiter = RateLimiter::new();
        assert_eq!(limiter.reserve("k"), Reservation::Ready);
        limiter.update("k", Some(1), Some(Duration::from_millis(60)), false);
        assert_eq!(limiter.reserve("k"), Reservation::Ready);
        match limiter.reserve("k") {
            Reservation::Wait(wait) => assert!(wait <= Duration::from_millis(60)),
            Reservation::Ready => panic!("bucket should be exhausted"),
        }
        // Other buckets are not affected by the exhausted one.
        assert_eq!(limiter.reserve("other"), Reservation::Ready);
        limiter.update("other", Some(5), Some(Duration::from_millis(60)), false);
        limiter.penalize("penalized", Duration::from_millis(10), false);
        assert!(matches!(limiter.reserve("penalized"), Reservation::Wait(_)));
        std::thread::sleep(Duration::from_millis(15));
        assert_eq!(limiter.reserve("penalized"), Reservation::Ready);
    }

    #[test]
    fn global_penalty_blocks_everything() {
        let limiter = RateLimiter::new();
        limiter.penalize("a", Duration::from_millis(50), true);
        assert!(matches!(limiter.reserve("b"), Reservation::Wait(_)));
        assert!(matches!(limiter.reserve("a"), Reservation::Wait(_)));
    }
}
