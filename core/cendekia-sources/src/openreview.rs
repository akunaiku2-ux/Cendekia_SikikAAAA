//! OpenReview API v2: open peer review forums and invitations.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, json_str, qs, Ctx};
use crate::error::Result;
use crate::model::{Author, Kind, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, ASSORTED};

pub const BASE: &str = "https://api2.openreview.net";

pub struct OpenReview;

fn map_note(n: &Value) -> Record {
    let content = n.get("content").cloned().unwrap_or_default();
    let title = json_str(&content, &["title", "value"])
        .unwrap_or("Untitled")
        .to_string();
    let mut r = Record::new("openreview", Kind::ConferencePaper, title);
    let id = json_str(n, &["id"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("openreview".into(), id.clone()));
        r.urls.push(format!("https://openreview.net/forum?id={id}"));
    }
    r.abstract_ = json_str(&content, &["abstract", "value"]).map(|s| s.to_string());
    if let Some(auths) = content
        .get("authors")
        .and_then(|a| a.get("value"))
        .and_then(|x| x.as_array())
    {
        for a in auths {
            if let Some(name) = a.as_str() {
                r.authors.push(Author {
                    name: name.to_string(),
                    ..Default::default()
                });
            }
        }
    }
    r.year = json_str(n, &["cdate"]).and_then(|_| None);
    r.venue = json_str(&content, &["venue", "value"]).map(|s| s.to_string());
    r.subjects = content
        .get("keywords")
        .and_then(|k| k.get("value"))
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    r.oa_status = OaStatus::Bronze;
    r.lang = Some("en".into());
    r
}

pub async fn search(ctx: &Ctx, q: &str, limit: u32) -> Result<Vec<Record>> {
    if q.trim().is_empty() {
        return Ok(vec![]);
    }
    let url = format!(
        "{BASE}/notes/search?{}",
        qs(&[
            ("term", q.to_string()),
            ("limit", limit.clamp(1, 50).to_string()),
            ("type", "terms".to_string())
        ])
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("notes").and_then(|x| x.as_array()) {
        for n in arr {
            let r = map_note(n);
            if !r.title.is_empty() && r.title != "Untitled" {
                out.push(r);
            }
        }
    }
    Ok(out)
}

/// Reviews (official comments) for a forum id (F18).
pub async fn reviews_for(ctx: &Ctx, forum_id: &str) -> Result<Vec<(String, String, String)>> {
    let url = format!("{BASE}/notes?forum={forum_id}&trash=false&limit=50");
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("notes").and_then(|x| x.as_array()) {
        for n in arr {
            let inv = json_str(n, &["invitations", "0"]).unwrap_or("").to_string();
            if !inv.contains("Official_Comment") && !inv.contains("Official_Review") {
                continue;
            }
            let c = n.get("content").cloned().unwrap_or_default();
            let summary = json_str(&c, &["summary", "value"])
                .or_else(|| json_str(&c, &["comment", "value"]))
                .unwrap_or("")
                .to_string();
            let rating = json_str(&c, &["rating", "value"]).unwrap_or("").to_string();
            let reviewer = json_str(&c, &["reviewer", "value"])
                .or_else(|| json_str(n, &["signatures", "0"]))
                .unwrap_or("anon")
                .to_string();
            out.push((summary, rating, reviewer));
        }
    }
    Ok(out)
}

#[async_trait]
impl Provider for OpenReview {
    fn id(&self) -> &'static str {
        "openreview"
    }
    fn kinds(&self) -> &'static [Kind] {
        ASSORTED
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::LookupById]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(ctx, &q.full_text(), q.page_size.clamp(1, 30)).await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Url(u) if u.contains("openreview.net") => {
                let nid = u.rsplit("id=").next().unwrap_or_default();
                let url = format!("{BASE}/notes?id={nid}");
                match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
                    Ok(v) => Ok(v
                        .get("notes")
                        .and_then(|x| x.as_array())
                        .and_then(|a| a.first())
                        .map(map_note)),
                    Err(_) => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }
}
