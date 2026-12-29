//! Error types for the `lolka` crate.

use std::fmt;

use serde::Deserialize;

/// An error returned by the Lolka Bot API.
///
/// Lolka may answer either with `{"error": "..."}` or with the Discord-style
/// `{"message": "...", "code": 10008, "errors": {...}}`.
#[derive(Debug, Clone)]
pub struct ApiError {
    /// HTTP status code.
    pub status: u16,
    /// Human readable error message.
    pub message: String,
    /// Discord-style numeric error code, if present.
    pub code: Option<i64>,
    /// Additional validation details (Discord `errors` object), if present.
    pub errors: Option<serde_free_value::Value>,
    /// Raw response body, always available for debugging.
    pub raw: String,
}

/// A tiny alias module so that `ApiError` keeps a `sonic_rs::Value` without
/// exposing the JSON backend in the public error surface more than necessary.
pub mod serde_free_value {
    pub use sonic_rs::Value;
}

impl ApiError {
    /// Parse an API error from a status code and a raw response body.
    pub fn from_body(status: u16, body: &[u8]) -> Self {
        #[derive(Deserialize)]
        struct RawError {
            #[serde(default)]
            error: Option<String>,
            #[serde(default)]
            message: Option<String>,
            #[serde(default)]
            code: Option<i64>,
            #[serde(default)]
            errors: Option<sonic_rs::Value>,
        }

        let raw = String::from_utf8_lossy(body).into_owned();
        let parsed: Option<RawError> = sonic_rs::from_slice(body).ok();

        let (message, code, errors) = match parsed {
            Some(err) => {
                let message = err
                    .error
                    .or(err.message)
                    .unwrap_or_else(|| default_status_message(status).to_string());
                (message, err.code, err.errors)
            }
            None => {
                let trimmed = raw.trim();
                let message = if trimmed.is_empty() {
                    default_status_message(status).to_string()
                } else {
                    trimmed.chars().take(512).collect()
                };
                (message, None, None)
            }
        };

        Self {
            status,
            message,
            code,
            errors,
            raw,
        }
    }

    /// Whether this error is an "unknown message" (Discord code 10008).
    pub fn is_unknown_message(&self) -> bool {
        self.code == Some(10008) || self.status == 404
    }

    /// Whether this error is an "unknown interaction" (Discord code 10062).
    pub fn is_unknown_interaction(&self) -> bool {
        self.code == Some(10062)
    }
}

fn default_status_message(status: u16) -> &'static str {
    match status {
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
        _ => "Unknown API error",
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Lolka API error (HTTP {}): {}",
            self.status, self.message
        )?;
        if let Some(code) = self.code {
            write!(f, " [code {code}]")?;
        }
        Ok(())
    }
}

impl std::error::Error for ApiError {}

/// The error type used across the whole crate.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[cfg(feature = "rest")]
    /// Transport-level HTTP error.
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    /// I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[cfg(feature = "gateway")]
    /// WebSocket transport error.
    #[error("WebSocket error: {0}")]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),

    /// JSON (de)serialization error.
    #[error("JSON error: {0}")]
    Json(String),

    /// The API responded with a non-success status code.
    #[error(transparent)]
    Api(#[from] ApiError),

    /// The Gateway closed the connection with a fatal code.
    #[error("gateway closed the connection with code {code}: {reason}")]
    GatewayClosed {
        /// WebSocket close code (for example `4004` for authentication failure).
        code: u16,
        /// Close reason sent by the server.
        reason: String,
    },

    /// A Gateway protocol failure that is not a close frame.
    #[error("gateway error: {0}")]
    Gateway(String),

    /// The token looks invalid or is empty.
    #[error("invalid bot token")]
    InvalidToken,

    /// All retry attempts were exhausted.
    #[error("request failed after {attempts} attempts: {reason}")]
    RetriesExhausted {
        /// Number of attempts made.
        attempts: u32,
        /// Description of the last failure.
        reason: String,
    },

    /// A response had an unexpected shape.
    #[error("unexpected response: {0}")]
    UnexpectedResponse(String),

    /// Any other error.
    #[error("{0}")]
    Other(String),
}

impl Error {
    /// Convenience constructor for arbitrary errors.
    pub fn other(message: impl Into<String>) -> Self {
        Self::Other(message.into())
    }

    /// Convenience constructor for JSON errors.
    pub fn json(err: impl fmt::Display) -> Self {
        Self::Json(err.to_string())
    }

    /// Returns the [`ApiError`] if this is an API error.
    pub fn as_api_error(&self) -> Option<&ApiError> {
        match self {
            Self::Api(err) => Some(err),
            _ => None,
        }
    }

    /// Returns `true` if this error is an API error with the given HTTP status.
    pub fn is_status(&self, status: u16) -> bool {
        matches!(self, Self::Api(err) if err.status == status)
    }
}

impl From<sonic_rs::Error> for Error {
    fn from(value: sonic_rs::Error) -> Self {
        Self::Json(value.to_string())
    }
}

/// Convenient result alias used by the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;
impl ApiError {
    /// HTTP 403.
    pub fn is_forbidden(&self) -> bool {
        self.status == 403
    }
    /// HTTP 404.
    pub fn is_not_found(&self) -> bool {
        self.status == 404
    }
    /// HTTP 429.
    pub fn is_rate_limited(&self) -> bool {
        self.status == 429
    }
}
