//! Project Gutenberg via Gutendex (catalog mirror of the official Gutenberg catalog).

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, json_str, qs, Ctx};
use crate::error::Result;
use crate::model::{Author, Kind, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, BOOK};
use crate::util::str_at;

pub const BASE: &str = "https://gutendex.com";

pub struct Gutenberg;

fn map_book(b: &Value) -> Record {
    let title = str_at(b, &["title"]).unwrap_or("Untitled").to_string();
    let mut r = Record::new("gutenberg", Kind::Book, title);
    let id = b
        .get("id")
        .map(|x| x.to_string().trim_matches('"').to_string())
        .unwrap_or_default();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("gutenberg".into(), id.clone()));
        r.urls
            .push(format!("https://www.gutenberg.org/ebooks/{id}"));
    }
    r.authors = b
        .get("authors")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    json_str(x, &["name"]).map(|s| Author {
                        name: s.to_string(),
                        ..Default::default()
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    r.lang = b
        .get("languages")
        .and_then(|x| x.as_array())
        .and_then(|a| a.first())
        .and_then(|s| s.as_str())
        .map(|s| s.to_string());
    r.oa_status = OaStatus::Diamond;
    r.abstract_ = Some("Teks lengkap domain publik".into());
    r.subjects = b
        .get("subjects")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(|s| s.to_string()))
                .take(8)
                .collect()
        })
        .unwrap_or_default();
    if let Some(fmts) = b.get("formats").and_then(|x| x.as_object()) {
        if let Some(txt) = fmts
            .get("text/plain; charset=utf-8")
            .and_then(|x| x.as_str())
        {
            r.urls.push(txt.to_string());
        }
    }
    r
}

pub async fn search(ctx: &Ctx, text: &str) -> Result<Vec<Record>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let url = format!("{BASE}/books?{}", qs(&[("search", text.to_string())]));
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("results").and_then(|x| x.as_array()) {
        for b in arr {
            out.push(map_book(b));
        }
    }
    Ok(out)
}

#[async_trait]
impl Provider for Gutenberg {
    fn id(&self) -> &'static str {
        "gutenberg"
    }
    fn kinds(&self) -> &'static [Kind] {
        BOOK
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(ctx, &q.full_text()).await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Local(x) => {
                let url = format!("{BASE}/books/{x}");
                match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
                    Ok(v) => Ok(Some(map_book(&v))),
                    Err(_) => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }
}
