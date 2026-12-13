//! DOAJ: Directory of Open Access Journals — journal metadata and article search.
//! Open API, no key required.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, json_get, Ctx};
use crate::error::Result;
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, ASSORTED};
use crate::util::{num_at, str_at, string_list};

pub const BASE: &str = "https://doaj.org/api";

pub struct Doaj;

fn map_article(v: &Value) -> Record {
    let b = v.get("bibjson").cloned().unwrap_or_default();
    let title = str_at(&b, &["title"]).unwrap_or("Untitled").to_string();
    let mut r = Record::new("doaj", Kind::Article, title);
    let id = str_at(v, &["id"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("doaj".into(), id));
    }
    r.year = num_at(&b, &["year"])
        .map(|y| y as i32)
        .or_else(|| crate::util::safe_year(str_at(&b, &["journal", "last_updated"])));
    r.abstract_ = str_at(&b, &["abstract"]).map(|s| s.to_string());
    r.venue = str_at(&b, &["journal", "title"]).map(|s| s.to_string());
    r.issn = string_list(
        b.get("journal")
            .and_then(|j| j.get("issns"))
            .unwrap_or(&Value::Null),
    );
    if let Some(auths) = b.get("author").and_then(|x| x.as_array()) {
        for a in auths {
            if let Some(name) = str_at(a, &["name"]) {
                r.authors.push(Author {
                    name: name.to_string(),
                    affiliation: str_at(a, &["affiliation"]).map(|s| s.to_string()),
                    orcid: str_at(a, &["orcid_id"]).map(|s| s.to_string()),
                    ..Default::default()
                });
            }
        }
    }
    if let Some(links) = b.get("link").and_then(|x| x.as_array()) {
        for l in links {
            let url = str_at(l, &["url"]).unwrap_or_default();
            if url.is_empty() {
                continue;
            }
            r.urls.push(url.to_string());
            let ty = str_at(l, &["type"]).unwrap_or("");
            if ty == "fulltext" {
                r.oa_locations.push(OaLocation {
                    url: url.to_string(),
                    version: Some("published".into()),
                    license: None,
                    host: Some("doaj".into()),
                    is_pdf: url.to_ascii_lowercase().contains(".pdf"),
                });
            }
        }
    }
    if let Some(ids) = v
        .get("bibjson")
        .and_then(|b| b.get("identifier"))
        .and_then(|x| x.as_array())
    {
        for i in ids {
            if str_at(i, &["type"]) == Some("doi") {
                r.doi = str_at(i, &["id"]).and_then(crate::normalize::norm_doi);
            }
        }
    }
    if !r.oa_locations.is_empty() {
        r.oa_status = OaStatus::Diamond;
    }
    r.subjects = string_list(b.get("subject").unwrap_or(&Value::Null));
    r
}

fn map_journal(v: &Value) -> Record {
    let b = v.get("bibjson").cloned().unwrap_or_default();
    let title = str_at(&b, &["title"]).unwrap_or("Untitled").to_string();
    let mut r = Record::new("doaj", Kind::Journal, title);
    r.issn = string_list(b.get("pissn").unwrap_or(&Value::Null))
        .into_iter()
        .chain(string_list(b.get("eissn").unwrap_or(&Value::Null)))
        .collect();
    if r.issn.is_empty() {
        if let Some(ids) = b.get("identifier").and_then(|x| x.as_array()) {
            for i in ids {
                if let Some(id) = str_at(i, &["id"]) {
                    if crate::normalize::issn_valid(id) {
                        r.issn.push(id.to_string());
                    }
                }
            }
        }
    }
    r.venue = str_at(&b, &["publisher", "name"]).map(|s| s.to_string());
    r.subjects = string_list(b.get("subject").unwrap_or(&Value::Null));
    r.abstract_ =
        str_at(&b, &["editorial", "review_process"]).map(|s| format!("Proses review: {s}"));
    if let Some(home) = str_at(&b, &["ref", "last_checked"]) {
        r.date = Some(home.to_string());
    }
    if let Some(lang) = string_list(b.get("language").unwrap_or(&Value::Null)).first() {
        r.lang = Some(lang.clone());
    }
    r
}

pub async fn search_articles(ctx: &Ctx, q: &str, page: u32, page_size: u32) -> Result<Vec<Record>> {
    let url = format!(
        "{BASE}/search/articles/{}?page={}&pageSize={}",
        percent_encoding::utf8_percent_encode(q, percent_encoding::NON_ALPHANUMERIC),
        page.max(1),
        page_size.clamp(1, 100)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("results").and_then(|x| x.as_array()) {
        for a in arr {
            out.push(map_article(a));
        }
    }
    Ok(out)
}

pub async fn search_journals(ctx: &Ctx, q: &str) -> Result<Vec<Record>> {
    let url = format!(
        "{BASE}/search/journals/{}?pageSize=10",
        percent_encoding::utf8_percent_encode(q, percent_encoding::NON_ALPHANUMERIC)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("results").and_then(|x| x.as_array()) {
        for j in arr {
            out.push(map_journal(j));
        }
    }
    Ok(out)
}

/// Check DOAJ presence for an ISSN (F14 badge, F15 review).
pub async fn by_issn(ctx: &Ctx, issn: &str) -> Result<bool> {
    let url = format!(
        "{BASE}/search/journals/issn:{}",
        percent_encoding::utf8_percent_encode(issn, percent_encoding::NON_ALPHANUMERIC)
    );
    let v = match fetch_json(ctx, &url, crate::cache::TTL_RETRACTION).await {
        Ok(v) => v,
        Err(_) => return Ok(false),
    };
    Ok(json_get(&v, &["total"])
        .and_then(|x| x.as_u64())
        .unwrap_or(0)
        > 0)
}

#[async_trait]
impl Provider for Doaj {
    fn id(&self) -> &'static str {
        "doaj"
    }
    fn kinds(&self) -> &'static [Kind] {
        ASSORTED
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::LookupById, Cap::OaLocations]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        if q.kinds == [Kind::Journal] {
            return search_journals(ctx, &q.full_text()).await;
        }
        search_articles(ctx, &q.full_text(), q.page, q.page_size.clamp(1, 50)).await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Doi(d) => {
                let url = format!(
                    "{BASE}/search/articles/doi:{}",
                    percent_encoding::utf8_percent_encode(d, percent_encoding::NON_ALPHANUMERIC)
                );
                let v = match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
                    Ok(v) => v,
                    Err(_) => return Ok(None),
                };
                Ok(v.get("results")
                    .and_then(|x| x.as_array())
                    .and_then(|a| a.first())
                    .map(map_article))
            }
            Ident::Issn(i) => {
                let url = format!(
                    "{BASE}/search/journals/issn:{}",
                    percent_encoding::utf8_percent_encode(i, percent_encoding::NON_ALPHANUMERIC)
                );
                let v = match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
                    Ok(v) => v,
                    Err(_) => return Ok(None),
                };
                Ok(v.get("results")
                    .and_then(|x| x.as_array())
                    .and_then(|a| a.first())
                    .map(map_journal))
            }
            _ => Ok(None),
        }
    }
}
