//! API keys: issuing, hashing, checking, and per-key rate limits.
//!
//! Keys are shown to the user exactly once, at signup. Only a SHA-256 hash
//! is stored, so a leaked database does not leak usable keys.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;
use sha2::{Digest, Sha256};

use crate::{AppState, error};

pub const HEADER: &str = "x-api-key";
const WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    Free,
    Pro,
}

impl Plan {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "free" => Some(Plan::Free),
            "pro" => Some(Plan::Pro),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Plan::Free => "free",
            Plan::Pro => "pro",
        }
    }

    pub fn requests_per_minute(self) -> u32 {
        match self {
            Plan::Free => 30,
            Plan::Pro => 300,
        }
    }
}

/// A new random key, e.g. `wk_3f9a...` (32 hex characters after the prefix).
pub fn generate_key() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("operating system random source");
    format!("wk_{}", hex::encode(bytes))
}

pub fn hash_key(key: &str) -> String {
    hex::encode(Sha256::digest(key.as_bytes()))
}

/// Fixed-window request counter per key hash.
#[derive(Default)]
pub struct RateLimiter {
    windows: Mutex<HashMap<String, (Instant, u32)>>,
}

impl RateLimiter {
    /// Count one request; false when the key is over its limit for this window.
    pub fn allow(&self, key_hash: &str, limit: u32) -> bool {
        let mut windows = self.windows.lock().expect("rate limiter lock");
        let now = Instant::now();
        let entry = windows.entry(key_hash.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= WINDOW {
            *entry = (now, 0);
        }
        if entry.1 >= limit {
            return false;
        }
        entry.1 += 1;
        true
    }
}

/// Middleware for every data endpoint: 401 without a valid key, 429 over the limit.
pub async fn require_api_key(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, error::ApiError> {
    let key = request
        .headers()
        .get(HEADER)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            error::ApiError::new(StatusCode::UNAUTHORIZED, "missing x-api-key header")
        })?;

    let key_hash = hash_key(key);
    let plan: Option<(String,)> = sqlx::query_as("SELECT plan FROM api_keys WHERE key_hash = ?")
        .bind(&key_hash)
        .fetch_optional(&state.pool)
        .await?;
    let plan = plan
        .and_then(|(p,)| Plan::parse(&p))
        .ok_or_else(|| error::ApiError::new(StatusCode::UNAUTHORIZED, "invalid API key"))?;

    if !state.limiter.allow(&key_hash, plan.requests_per_minute()) {
        return Err(error::ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate limit exceeded, try again in a minute",
        ));
    }
    Ok(next.run(request).await)
}
