//! Internet Archive Wayback Machine: availability check and Save Page Now (F11).
//! SPN requires the user's own key.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, json_str, qs, Ctx};
use crate::error::{Error, Result};
use crate::model::Kind;
use crate::provider::{Cap, Caps, Ident, Provider, Query};

pub const AVAILABLE: &str = "https://archive.org/wayback/available";
pub const SPN: &str = "https://web.archive.org/save";

pub struct Wayback;

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub url: String,
    pub timestamp: String,
    pub available: bool,
}

/// Check the closest snapshot. Returns Ok(None) when no snapshot exists.
pub async fn available(ctx: &Ctx, url: &str) -> Result<Option<Snapshot>> {
    let req = format!("{AVAILABLE}?{}", qs(&[("url", url.to_string())]));
    let v = fetch_json(ctx, &req, crate::cache::TTL_CITATIONS).await?;
    if json_str(&v, &["archived_snapshots", "closest", "available"]) == Some("true") {
        Ok(Some(Snapshot {
            url: json_str(&v, &["archived_snapshots", "closest", "url"])
                .unwrap_or("")
                .to_string(),
            timestamp: json_str(&v, &["archived_snapshots", "closest", "timestamp"])
                .unwrap_or("")
                .to_string(),
            available: true,
        }))
    } else {
        Ok(None)
    }
}

/// Lightweight liveness probe (HEAD then ranged GET) for library link checks (F11).
pub async fn probe(ctx: &Ctx, url: &str) -> Result<(u16, bool)> {
    let head = ctx.client.head(url).send().await;
    match head {
        Ok(resp) => {
            let s = resp.status().as_u16();
            if s == 405 || s == 403 || s == 501 {
                let get = ctx
                    .client
                    .get(url)
                    .header("Range", "bytes=0-0")
                    .send()
                    .await?;
                let gs = get.status().as_u16();
                return Ok((gs, gs < 400));
            }
            Ok((s, s < 400))
        }
        Err(_) => {
            let get = ctx
                .client
                .get(url)
                .header("Range", "bytes=0-0")
                .send()
                .await?;
            let gs = get.status().as_u16();
            Ok((gs, gs < 400))
        }
    }
}

/// Save Page Now with the user's SPN key (never embedded in the app).
pub async fn save_now(ctx: &Ctx, url: &str) -> Result<String> {
    let key = ctx.keys.get("wayback").ok_or(Error::KeyMissing {
        service: "Wayback SPN",
    })?;
    let req = format!("{SPN}/{url}");
    let resp = ctx
        .client
        .post(&req)
        .header("Authorization", format!("LOW {key}"))
        .header("Accept", "application/json")
        .send()
        .await?;
    let status = resp.status();
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(Error::Http {
            status: status.as_u16(),
            body_excerpt: body.to_string().chars().take(200).collect(),
        });
    }
    Ok(json_str(&body, &["job_id"])
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("https://web.archive.org/web/{url}")))
}

#[async_trait]
impl Provider for Wayback {
    fn id(&self) -> &'static str {
        "wayback"
    }
    fn kinds(&self) -> &'static [Kind] {
        &[Kind::Other]
    }
    fn capabilities(&self) -> Caps {
        &[Cap::LookupById]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<crate::model::Record>> {
        let _ = (q, ctx);
        Ok(vec![])
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<crate::model::Record>> {
        match id {
            Ident::Url(u) => match available(ctx, u).await? {
                Some(s) => {
                    let mut r = crate::model::Record::new(
                        "wayback",
                        Kind::Other,
                        "Snapshot Wayback".to_string(),
                    );
                    r.urls.push(s.url);
                    r.abstract_ = Some(format!("Arsip tanggal {}", s.timestamp));
                    Ok(Some(r))
                }
                None => Ok(None),
            },
            _ => Ok(None),
        }
    }
}
