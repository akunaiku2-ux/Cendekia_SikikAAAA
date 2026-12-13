//! CORE v3 API (needs the user's own free key): full-text repository records.

use crate::ctx::Ctx;
use async_trait::async_trait;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, ARTICLE};
use crate::util::str_at;

pub const BASE: &str = "https://api.core.ac.uk/v3";

pub struct CoreApi;

fn key(ctx: &Ctx) -> Result<&str> {
    ctx.keys
        .get("core")
        .ok_or(Error::KeyMissing { service: "CORE" })
}

fn map_work(w: &Value) -> Record {
    let title = str_at(w, &["title"]).unwrap_or("Untitled").to_string();
    let mut r = Record::new("core", Kind::Article, title);
    let id = w
        .get("id")
        .map(|x| x.to_string().trim_matches('"').to_string())
        .unwrap_or_default();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("core".into(), id.clone()));
    }
    if let Some(doi) = str_at(w, &["doi"]) {
        r.doi = crate::normalize::norm_doi(doi);
    }
    r.year = w
        .get("yearPublished")
        .and_then(|y| y.as_i64())
        .map(|y| y as i32)
        .or_else(|| crate::util::safe_year(str_at(w, &["publishedDate"])));
    r.abstract_ = str_at(w, &["abstract"]).map(|s| s.to_string());
    r.citation_count = w.get("citationCount").and_then(|x| x.as_i64());
    if let Some(arr) = w.get("authors").and_then(|x| x.as_array()) {
        for a in arr {
            if let Some(name) = str_at(a, &["name"]) {
                r.authors.push(Author {
                    name: name.to_string(),
                    ..Default::default()
                });
            }
        }
    }
    if let Some(dl) = str_at(w, &["downloadUrl"]) {
        if !dl.is_empty() {
            r.oa_locations.push(OaLocation {
                url: dl.to_string(),
                version: Some("published".into()),
                license: str_at(w, &["license"]).map(|s| crate::license::license_id_from_url(s)),
                host: Some("core".into()),
                is_pdf: dl.to_ascii_lowercase().contains(".pdf"),
            });
            r.oa_status = OaStatus::Green;
        }
    }
    if let Some(links) = w.get("links").and_then(|x| x.as_array()) {
        for l in links {
            if let Some(url) = str_at(l, &["url"]) {
                r.urls.push(url.to_string());
            }
        }
    }
    if let Some(lang) = str_at(w, &["language", "code"]) {
        r.lang = Some(lang.to_string());
    }
    if let Some(src) = str_at(w, &["dataProvider", "name"]) {
        r.venue = Some(src.to_string());
    }
    r
}

pub async fn search(
    ctx: &Ctx,
    q: &str,
    limit: u32,
    year_from: Option<i32>,
    only_oa: bool,
) -> Result<Vec<Record>> {
    if q.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut query = format!("({q})");
    if let Some(y) = year_from {
        query = format!("({query} AND yearPublished>={y})");
    }
    if only_oa {
        query = format!("({query} AND downloadUrl:*)");
    }
    let body = serde_json::json!({ "q": query, "limit": limit.clamp(1, 50) });
    let url = format!("{BASE}/search/works");
    let resp = ctx
        .client
        .post(&url)
        .header("Authorization", format!("Bearer {}", key(ctx)?))
        .json(&body)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(match status.as_u16() {
            401 | 403 => Error::Http {
                status: status.as_u16(),
                body_excerpt: "check CORE key".into(),
            },
            429 => Error::RateLimited {
                retry_after_secs: None,
            },
            _ => Error::Http {
                status: status.as_u16(),
                body_excerpt: String::new(),
            },
        });
    }
    let v: Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("results").and_then(|x| x.as_array()) {
        for w in arr {
            out.push(map_work(w));
        }
    }
    Ok(out)
}

pub async fn get_work(ctx: &Ctx, id: &str) -> Result<Option<Record>> {
    let url = format!("{BASE}/works/{id}");
    let resp = ctx
        .client
        .get(&url)
        .header("Authorization", format!("Bearer {}", key(ctx)?))
        .send()
        .await?;
    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    let v: Value = resp.json().await?;
    Ok(Some(map_work(&v)))
}

#[async_trait]
impl Provider for CoreApi {
    fn id(&self) -> &'static str {
        "core"
    }
    fn kinds(&self) -> &'static [Kind] {
        ARTICLE
    }
    fn capabilities(&self) -> Caps {
        &[
            Cap::Search,
            Cap::LookupById,
            Cap::OaLocations,
            Cap::FullText,
        ]
    }
    fn ready(&self, ctx: &Ctx) -> bool {
        ctx.keys.get("core").is_some()
    }
    fn key_service(&self) -> Option<&'static str> {
        Some("core")
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(
            ctx,
            &q.full_text(),
            q.page_size.clamp(1, 50),
            q.year_from,
            q.only_oa,
        )
        .await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Local(x) | Ident::Url(x) => get_work(ctx, x).await,
            _ => Ok(None),
        }
    }
}
