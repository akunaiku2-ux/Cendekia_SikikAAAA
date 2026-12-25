//! Context handed to every provider: shared client, cache, limiter, user keys,
//! polite-pool email, and quota-saving policy.

use std::sync::{Arc, Mutex};

use crate::cache::HttpCache;
use crate::error::{Error, Result};
use crate::http::{looks_like_html, NetPolicy};
use crate::limits::{Limiters, Waited};

#[derive(Debug, Clone, Default)]
pub struct UserKeys {
    pub email: Option<String>,
    pub bps_key: Option<String>,
    pub core_key: Option<String>,
    pub semantic_scholar_key: Option<String>,
    pub wayback_key: Option<String>,
    pub openalex_key: Option<String>,
    pub crossref_email: Option<String>,
    pub google_books_key: Option<String>,
    pub zotero_user_id: Option<String>,
    pub zotero_key: Option<String>,
    pub ai_key: Option<String>,
    pub ai_provider: Option<String>,
    pub ai_base_url: Option<String>,
    pub ai_model: Option<String>,
}

impl UserKeys {
    pub fn get(&self, service: &str) -> Option<&str> {
        let raw = match service {
            "email" => self.email.as_deref(),
            "bps" => self.bps_key.as_deref(),
            "core" => self.core_key.as_deref(),
            "semantic_scholar" => self.semantic_scholar_key.as_deref(),
            "wayback" => self.wayback_key.as_deref(),
            "openalex" => self.openalex_key.as_deref(),
            "crossref_email" => self.crossref_email.as_deref(),
            "google_books" => self.google_books_key.as_deref(),
            "zotero_user" => self.zotero_user_id.as_deref(),
            "zotero" => self.zotero_key.as_deref(),
            "ai" => self.ai_key.as_deref(),
            _ => None,
        };
        raw.filter(|s| !s.trim().is_empty())
    }
}

/// Quota-saving switches that providers must honour.
#[derive(Debug, Clone)]
pub struct QuotaPolicy {
    pub save_data: bool,
    /// Bytes per response beyond which an error is returned (adaptive).
    pub max_response_bytes: usize,
    pub cache_multiplier: i64,
}

impl Default for QuotaPolicy {
    fn default() -> Self {
        Self {
            save_data: false,
            max_response_bytes: 24 * 1024 * 1024,
            cache_multiplier: 1,
        }
    }
}

/// Ctx carries shared services. It is cloned per request fan-out.
#[derive(Clone)]
pub struct Ctx {
    pub client: reqwest::Client,
    pub cache: HttpCache,
    pub limits: Arc<Limiters>,
    pub keys: Arc<UserKeys>,
    pub quota: Arc<QuotaPolicy>,
    pub policy: Arc<NetPolicy>,
    /// Per-domain cleartext opt-ins explicitly enabled by the user (H6 exception).
    pub cleartext_hosts: Arc<Mutex<Vec<String>>>,
    pub lang_hint: Option<String>,
}

impl Ctx {
    pub fn new(
        client: reqwest::Client,
        cache: HttpCache,
        limits: Arc<Limiters>,
        keys: Arc<UserKeys>,
        policy: Arc<NetPolicy>,
    ) -> Self {
        Self {
            client,
            cache,
            limits,
            keys,
            quota: Arc::new(QuotaPolicy::default()),
            policy,
            cleartext_hosts: Arc::new(Mutex::new(Vec::new())),
            lang_hint: None,
        }
    }

    pub fn host(url: &str) -> String {
        url::Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
            .unwrap_or_default()
    }

    /// POST JSON (used by Zotero sync). Returns the response body bytes.
    pub async fn post_json(
        &self,
        url: &str,
        body: &serde_json::Value,
        bearer: Option<&str>,
    ) -> Result<Vec<u8>> {
        let host = Ctx::host(url);
        if host.is_empty() {
            return Err(Error::Config(format!("bad url: {url}")));
        }
        let mut req = self.client.post(url).json(body);
        if let Some(token) = bearer {
            req = req
                .header("Zotero-API-Version", "3")
                .header("Authorization", format!("Bearer {token}"));
        }
        let resp = req.send().await?;
        if !resp.status().is_success() {
            return Err(Error::Http {
                status: resp.status().as_u16(),
                body_excerpt: resp
                    .text()
                    .await
                    .unwrap_or_default()
                    .chars()
                    .take(200)
                    .collect(),
            });
        }
        Ok(resp.bytes().await?.to_vec())
    }

    /// Ping a host for F57 "test connection".
    pub async fn ping(&self, url: &str) -> Result<i64> {
        let started = std::time::Instant::now();
        let resp = self.client.head(url).send().await?;
        Ok(started.elapsed().as_millis() as i64
            - i64::from(!resp.status().is_success()) * 1_000_000)
    }
}

/// Perform a GET honouring cache, token-bucket, breaker, retries (max 2, jittered
/// backoff on 429/5xx/timeout) and `Retry-After`.
pub async fn fetch(
    ctx: &Ctx,
    url: &str,
    ttl_secs: i64,
    extra_headers: &[(&str, &str)],
) -> Result<Vec<u8>> {
    let host = Ctx::host(url);
    if host.is_empty() {
        return Err(Error::Config(format!("bad url: {url}")));
    }
    let cache_key = cache_key_for(url, extra_headers);
    let now = crate::model::cendekia_time_now();
    let effective_ttl = ttl_secs * ctx.quota.cache_multiplier.max(1);
    if let Some(entry) = ctx.cache.get(&cache_key, now) {
        return Ok(entry.body);
    }

    let mut retry = 0u32;
    loop {
        match ctx.limits.acquire(&host, now_millis()) {
            Ok(()) => {}
            Err(Waited::Wait(ms)) => {
                if ms > 3_000 {
                    return Err(Error::RateLimited {
                        retry_after_secs: Some(ms / 1000),
                    });
                }
                tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
            }
            Err(Waited::Open { until_ms }) => {
                return Err(Error::CircuitOpen {
                    host: host.clone(),
                    until_unix: until_ms / 1000,
                })
            }
        }

        let mut req = ctx.client.get(url);
        for (k, v) in extra_headers {
            req = req.header(*k, *v);
        }
        let outcome = req.send().await;
        match outcome {
            Ok(resp) => {
                let status = resp.status();
                if status.is_success() {
                    let bytes = resp.bytes().await?;
                    if bytes.len() > ctx.quota.max_response_bytes {
                        ctx.limits.record_failure(&host, now_millis());
                        return Err(Error::TooLarge);
                    }
                    if looks_like_html(&bytes) {
                        ctx.limits.record_failure(&host, now_millis());
                        return Err(Error::Parse("unexpected HTML response".into()));
                    }
                    ctx.limits.record_success(&host);
                    let _ = ctx
                        .cache
                        .put(&cache_key, url, &bytes, effective_ttl, None, now);
                    return Ok(bytes.to_vec());
                }
                if status.as_u16() == 429 || status.is_server_error() {
                    let retry_after = resp
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.parse::<u64>().ok());
                    ctx.limits.record_failure(&host, now_millis());
                    if retry >= 2 {
                        return Err(if status.as_u16() == 429 {
                            Error::RateLimited {
                                retry_after_secs: retry_after,
                            }
                        } else {
                            Error::Http {
                                status: status.as_u16(),
                                body_excerpt: String::new(),
                            }
                        });
                    }
                    let base = retry_after.unwrap_or(1 << retry).clamp(1, 30) * 1000;
                    let jitter = pseudo_jitter(url, retry) % 500;
                    tokio::time::sleep(std::time::Duration::from_millis(base + jitter)).await;
                    retry += 1;
                    continue;
                }
                let status_u16 = status.as_u16();
                let retry_after = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok());
                return Err(match status_u16 {
                    404 => Error::NotFound,
                    401 | 403 => Error::Http {
                        status: status_u16,
                        body_excerpt: "auth required or forbidden".into(),
                    },
                    429 => Error::RateLimited {
                        retry_after_secs: retry_after,
                    },
                    _ => Error::Http {
                        status: status_u16,
                        body_excerpt: String::new(),
                    },
                });
            }
            Err(e) => {
                ctx.limits.record_failure(&host, now_millis());
                if retry >= 2 {
                    return Err(e.into());
                }
                let backoff = (1u64 << retry) * 500 + (pseudo_jitter(url, retry) % 300);
                tokio::time::sleep(std::time::Duration::from_millis(backoff)).await;
                retry += 1;
            }
        }
    }
}

pub fn now_millis() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn pseudo_jitter(seed: &str, salt: u32) -> u64 {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(seed.as_bytes());
    h.update(salt.to_le_bytes());
    let d = h.finalize();
    u64::from_le_bytes(d[..8].try_into().unwrap_or([0; 8]))
}

pub fn cache_key_for(url: &str, headers: &[(&str, &str)]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(url.as_bytes());
    for (k, v) in headers {
        h.update(k.as_bytes());
        h.update(b":");
        h.update(v.as_bytes());
        h.update(b"|");
    }
    crate::model::short_hash(&format!("{:x}", h.finalize()))
}

/// JSON fetch with tolerant parsing: returns Value, callers pick fields with defaults.
/// Download a large asset (an index shard) that must not enter the HTTP cache.
///
/// `fetch` is built for API payloads: it caps bodies at `max_response_bytes` and
/// stores every success in `http_cache`. A shard is both too large and pointless to
/// cache -- the caller writes it to its own file -- so caching it would double the
/// on-device footprint. Here the body is only checked against GitHub's own size limit.
pub async fn fetch_asset(ctx: &Ctx, url: &str) -> Result<Vec<u8>> {
    const MAX_ASSET_BYTES: usize = 256 * 1024 * 1024;
    let host = Ctx::host(url);
    if host.is_empty() {
        return Err(Error::Config(format!("bad url: {url}")));
    }
    match ctx.limits.acquire(&host, now_millis()) {
        Ok(()) => {}
        Err(Waited::Wait(ms)) => {
            if ms > 3_000 {
                return Err(Error::RateLimited {
                    retry_after_secs: Some(ms / 1000),
                });
            }
            tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
        }
        Err(Waited::Open { until_ms }) => {
            return Err(Error::CircuitOpen {
                host: host.clone(),
                until_unix: until_ms / 1000,
            })
        }
    }
    let resp = ctx.client.get(url).send().await?;
    let status = resp.status();
    if !status.is_success() {
        ctx.limits.record_failure(&host, now_millis());
        return Err(Error::Http {
            status: status.as_u16(),
            body_excerpt: String::new(),
        });
    }
    if let Some(len) = resp.content_length() {
        if len as usize > MAX_ASSET_BYTES {
            return Err(Error::TooLarge);
        }
    }
    let bytes = resp.bytes().await?;
    if bytes.len() > MAX_ASSET_BYTES {
        return Err(Error::TooLarge);
    }
    // A GitHub 404 for a missing shard is served as HTML; never hand that to zstd.
    if looks_like_html(&bytes) {
        ctx.limits.record_failure(&host, now_millis());
        return Err(Error::Parse("unexpected HTML response".into()));
    }
    ctx.limits.record_success(&host);
    Ok(bytes.to_vec())
}

pub async fn fetch_json(ctx: &Ctx, url: &str, ttl_secs: i64) -> Result<serde_json::Value> {
    let bytes = fetch(ctx, url, ttl_secs, &[]).await?;
    serde_json::from_slice(&bytes).map_err(|e| Error::Parse(format!("json: {e}")))
}

pub fn json_get<'a>(v: &'a serde_json::Value, path: &[&str]) -> Option<&'a serde_json::Value> {
    let mut cur = v;
    for p in path {
        cur = cur.get(*p)?;
    }
    Some(cur)
}

pub fn json_str<'a>(v: &'a serde_json::Value, path: &[&str]) -> Option<&'a str> {
    json_get(v, path)?.as_str()
}

pub fn json_i64(v: &serde_json::Value, path: &[&str]) -> Option<i64> {
    let x = json_get(v, path)?;
    x.as_i64()
        .or_else(|| x.as_f64().map(|f| f as i64))
        .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
}

pub fn json_str_list(v: &serde_json::Value, path: &[&str]) -> Vec<String> {
    json_get(v, path)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|i| i.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// Build a query string from pairs, percent-encoding values.
pub fn qs(pairs: &[(&str, String)]) -> String {
    let mut out = String::new();
    for (i, (k, v)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push('&');
        }
        out.push_str(k);
        out.push('=');
        out.push_str(
            &percent_encoding::utf8_percent_encode(v, percent_encoding::NON_ALPHANUMERIC)
                .to_string(),
        );
    }
    out
}

fn ai_openai_target(
    provider: &str,
    model: Option<&str>,
    base_url: Option<&str>,
) -> Option<(String, String, bool)> {
    let clean_base = base_url.map(str::trim).filter(|s| !s.is_empty());
    let clean_model = model.map(str::trim).filter(|s| !s.is_empty());
    match provider {
        // SettingsScreen offers `ollama` as a first-class chip; route it to its
        // OpenAI-compatible endpoint without demanding a cloud API key.
        "ollama" | "local" => {
            let raw_base = clean_base.unwrap_or("http://127.0.0.1:11434/v1");
            let trimmed = raw_base.trim_end_matches('/');
            let has_path = url::Url::parse(trimmed)
                .ok()
                .map(|u| !u.path().is_empty() && u.path() != "/")
                .unwrap_or(false);
            let base = if has_path {
                trimmed.to_string()
            } else {
                format!("{trimmed}/v1")
            };
            let m = clean_model.unwrap_or("llama3.2").to_string();
            Some((format!("{base}/chat/completions"), m, false))
        }
        "openai" | "compatible" | "openrouter" | "groq" | "deepseek" | "custom" => {
            let raw_base = clean_base.unwrap_or("https://api.openai.com/v1");
            let base = raw_base.trim_end_matches('/');
            let m = clean_model.unwrap_or("gpt-4o-mini").to_string();
            Some((format!("{base}/chat/completions"), m, true))
        }
        _ => None,
    }
}

/// BYOK AI completion. Supports OpenAI-compatible chat completions (including local
/// Ollama), Anthropic messages, and Google Gemini. The user's key never leaves the
/// device except to the provider they configured.
pub async fn ai_complete(
    ctx: &Ctx,
    provider: &str,
    model: Option<&str>,
    base_url: Option<&str>,
    system: &str,
    prompt: &str,
) -> Result<String> {
    if let Some((url, model_name, needs_key)) = ai_openai_target(provider, model, base_url) {
        let key = if needs_key {
            let k = ctx.keys.get("ai");
            Some(k.ok_or(Error::KeyMissing { service: "ai" })?)
        } else {
            ctx.keys.get("ai")
        };
        let body = serde_json::json!({
            "model": model_name,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": prompt},
            ],
            "temperature": 0.2,
            "max_tokens": 1200,
        });
        let mut req = ctx.client.post(&url).json(&body);
        if let Some(k) = key {
            req = req.header("Authorization", format!("Bearer {k}"));
        }
        let resp = req.send().await?;
        if !resp.status().is_success() {
            return Err(Error::Http {
                status: resp.status().as_u16(),
                body_excerpt: String::new(),
            });
        }
        let v: serde_json::Value = resp.json().await?;
        return Ok(json_str(&v, &["choices", "0", "message", "content"])
            .unwrap_or("")
            .to_string());
    }

    let key = ctx
        .keys
        .get("ai")
        .ok_or(Error::KeyMissing { service: "ai" })?;
    match provider {
        "anthropic" | "claude" => {
            let base = base_url
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("https://api.anthropic.com/v1")
                .trim_end_matches('/');
            let url = format!("{base}/messages");
            let model = model
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("claude-sonnet-4-5");
            let body = serde_json::json!({
                "model": model,
                "max_tokens": 1200,
                "system": system,
                "messages": [{"role": "user", "content": prompt}],
            });
            let resp = ctx
                .client
                .post(&url)
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .json(&body)
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(Error::Http {
                    status: resp.status().as_u16(),
                    body_excerpt: String::new(),
                });
            }
            let v: serde_json::Value = resp.json().await?;
            Ok(json_str(&v, &["content", "0", "text"])
                .unwrap_or("")
                .to_string())
        }
        "gemini" | "google" => {
            let model = model
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("gemini-2.0-flash");
            let base = base_url
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("https://generativelanguage.googleapis.com")
                .trim_end_matches('/');
            let url = format!("{base}/v1beta/models/{model}:generateContent?key={key}");
            let body = serde_json::json!({
                "system_instruction": {"parts": [{"text": system}]},
                "contents": [{"role": "user", "parts": [{"text": prompt}]}],
            });
            let resp = ctx.client.post(&url).json(&body).send().await?;
            if !resp.status().is_success() {
                return Err(Error::Http {
                    status: resp.status().as_u16(),
                    body_excerpt: String::new(),
                });
            }
            let v: serde_json::Value = resp.json().await?;
            Ok(
                json_str(&v, &["candidates", "0", "content", "parts", "0", "text"])
                    .unwrap_or("")
                    .to_string(),
            )
        }
        other => Err(Error::Config(format!("penyedia AI tidak dikenal: {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollama_uses_local_openai_endpoint_without_requiring_key() {
        let target = ai_openai_target("ollama", None, None);
        let (url, model, needs_key) = target.expect("ollama supported");
        assert_eq!(url, "http://127.0.0.1:11434/v1/chat/completions");
        assert_eq!(model, "llama3.2");
        assert!(!needs_key);
    }

    #[test]
    fn openai_requires_key_and_strips_trailing_slash() {
        let base = "https://example.test/v1/";
        let target = ai_openai_target("openai", Some("gpt-4o"), Some(base));
        let (url, model, needs_key) = target.expect("openai supported");
        assert_eq!(url, "https://example.test/v1/chat/completions");
        assert_eq!(model, "gpt-4o");
        assert!(needs_key);
    }

    #[test]
    fn ollama_appends_v1_when_path_is_root() {
        let target = ai_openai_target("ollama", None, Some("http://127.0.0.1:11434"));
        let (url, _, _) = target.expect("ollama supported");
        assert_eq!(url, "http://127.0.0.1:11434/v1/chat/completions");
    }

    #[test]
    fn unknown_provider_returns_none_here() {
        assert!(ai_openai_target("unknown_vendor", None, None).is_none());
    }
}
