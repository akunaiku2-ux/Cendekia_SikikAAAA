//! Central error type shared across crates. Every network/parse failure is a value,
//! never a panic: the FFI layer wraps calls in `catch_unwind` as a second belt.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Network(String),
    Timeout,
    RateLimited { retry_after_secs: Option<u64> },
    Http { status: u16, body_excerpt: String },
    Parse(String),
    NotFound,
    KeyMissing { service: &'static str },
    Config(String),
    Db(String),
    Offline,
    PolicyBlocked(String),
    CircuitOpen { host: String, until_unix: i64 },
    TooLarge,
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Network(m) => write!(f, "network error: {m}"),
            Error::Timeout => write!(f, "request timed out"),
            Error::RateLimited { retry_after_secs } => match retry_after_secs {
                Some(s) => write!(f, "rate limited, retry after {s}s"),
                None => write!(f, "rate limited"),
            },
            Error::Http {
                status,
                body_excerpt,
            } => write!(f, "http {status}: {body_excerpt}"),
            Error::Parse(m) => write!(f, "parse error: {m}"),
            Error::NotFound => write!(f, "not found"),
            Error::KeyMissing { service } => write!(f, "API key required for {service}"),
            Error::Config(m) => write!(f, "configuration error: {m}"),
            Error::Db(m) => write!(f, "database error: {m}"),
            Error::Offline => write!(f, "offline"),
            Error::PolicyBlocked(m) => write!(f, "blocked by policy: {m}"),
            Error::CircuitOpen { host, until_unix } => {
                write!(f, "circuit open for {host} until {until_unix}")
            }
            Error::TooLarge => write!(f, "response or file too large"),
            Error::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            Error::Timeout
        } else {
            Error::Network(e.to_string())
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Parse(e.to_string())
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Db(e.to_string())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Network(e.to_string())
    }
}

/// Stable machine-readable code so the Kotlin UI can map to localized strings.
impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Network(_) => "network",
            Error::Timeout => "timeout",
            Error::RateLimited { .. } => "rate_limited",
            Error::Http { status, .. } => match status {
                401 | 403 => "forbidden",
                404 => "not_found",
                _ => "http_error",
            },
            Error::Parse(_) => "parse",
            Error::NotFound => "not_found",
            Error::KeyMissing { .. } => "key_missing",
            Error::Config(_) => "config",
            Error::Db(_) => "db",
            Error::Offline => "offline",
            Error::PolicyBlocked(_) => "policy_blocked",
            Error::CircuitOpen { .. } => "circuit_open",
            Error::TooLarge => "too_large",
            Error::Cancelled => "cancelled",
        }
    }
}
