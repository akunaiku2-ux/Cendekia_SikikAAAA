//! WebAPI BPS (Badan Pusat Statistik). Requires the user's own key (`key` parameter),
//! obtained from https://webapi.bps.go.id. Covers domains, subjects, variables,
//! dynamic data, publications and static tables — everything F08/F21/F49 need.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, json_str, qs, Ctx};
use crate::error::{Error, Result};
use crate::model::{Kind, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, DATASET};

pub const BASE: &str = "https://webapi.bps.go.id/v1/api";

pub struct Bps;

fn key(ctx: &Ctx) -> Result<&str> {
    ctx.keys.get("bps").ok_or(Error::KeyMissing {
        service: "BPS WebAPI",
    })
}

fn with_key(ctx: &Ctx, path: &str, extra: &[(&str, String)]) -> Result<String> {
    let mut pairs: Vec<(&str, String)> = vec![("key", key(ctx)?.to_string())];
    pairs.extend(extra.iter().map(|(k, v)| (*k, v.clone())));
    Ok(format!("{BASE}/{path}?{}", qs(&pairs)))
}

/// Domains (provinces and kabupaten/kota) — used to map region names to BPS codes.
pub async fn domains(ctx: &Ctx, prov_http: &str) -> Result<Vec<(String, String)>> {
    let _ = prov_http;
    let url = with_key(ctx, "domain", &[("type", "prov".to_string())])?;
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = parse_domain_list(&v);
    if !prov_http.is_empty() {
        let url = with_key(ctx, &format!("domain/type/{prov_http}"), &[])?;
        if let Ok(v) = fetch_json(ctx, &url, crate::cache::TTL_STATS).await {
            out.extend(parse_domain_list(&v));
        }
    }
    Ok(out)
}

fn parse_domain_list(v: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let data = v.get("data").unwrap_or(v);
    let arr = data
        .get(1)
        .and_then(|x| x.as_array())
        .or_else(|| data.as_array());
    if let Some(arr) = arr {
        for d in arr {
            if let (Some(id), Some(name)) = (
                json_str(d, &["domain_id"]).or_else(|| json_str(d, &["domainid"])),
                json_str(d, &["domain_name"]).or_else(|| json_str(d, &["domainname"])),
            ) {
                out.push((id.to_string(), name.to_string()));
            }
        }
    }
    out
}

/// Subjects for a domain.
pub async fn subjects(ctx: &Ctx, domain: &str) -> Result<Vec<(String, String)>> {
    let url = with_key(ctx, &format!("domain/{domain}/subject"), &[])?;
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("data")
        .and_then(|d| d.get(1))
        .and_then(|x| x.as_array())
    {
        for s in arr {
            if let (Some(id), Some(name)) = (
                s.get("sub_id").and_then(|x| x.as_str()),
                s.get("title").and_then(|x| x.as_str()),
            ) {
                out.push((id.to_string(), name.to_string()));
            }
        }
    }
    Ok(out)
}

/// Variables for a subject.
pub async fn variables(ctx: &Ctx, domain: &str, subject: &str) -> Result<Vec<(String, String)>> {
    let url = with_key(ctx, &format!("domain/{domain}/subject/{subject}"), &[])?;
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("data")
        .and_then(|d| d.get(1))
        .and_then(|x| x.as_array())
    {
        for s in arr {
            if let (Some(id), Some(name)) = (
                s.get("var_id")
                    .and_then(|x| x.as_str())
                    .or_else(|| s.get("var_id").and_then(|x| x.as_i64()).map(|_| "")),
                s.get("title").and_then(|x| x.as_str()),
            ) {
                let id = if id.is_empty() {
                    s.get("var_id")
                        .and_then(|x| x.as_i64())
                        .map(|v| v.to_string())
                        .unwrap_or_default()
                } else {
                    id.to_string()
                };
                if !id.is_empty() {
                    out.push((id, name.to_string()));
                }
            }
        }
    }
    Ok(out)
}

/// Dynamic table data (the main data fetch for F08).
pub async fn dynamic_data(ctx: &Ctx, domain: &str, var: &str) -> Result<Vec<BpsRow>> {
    let url = with_key(
        ctx,
        &format!("data/domain/{domain}/var/{var}"),
        &[("lang", "ind".to_string())],
    )?;
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("data")
        .and_then(|d| d.get(1))
        .and_then(|x| x.as_array())
    {
        for r in arr {
            out.push(BpsRow {
                var: r
                    .get("var_id")
                    .map(|x| x.to_string().trim_matches('"').to_string())
                    .unwrap_or_default(),
                label: r
                    .get("label")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                unit: r
                    .get("unit")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                period: r
                    .get("th")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                value: r.get("value").and_then(|x| x.as_f64()).or_else(|| {
                    r.get("value")
                        .and_then(|x| x.as_str())
                        .and_then(|s| s.replace(',', ".").parse().ok())
                }),
            });
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct BpsRow {
    pub var: String,
    pub label: String,
    pub unit: String,
    pub period: String,
    pub value: Option<f64>,
}

/// Publications list (metadata objects for search results F08/F09).
pub async fn publications(ctx: &Ctx, domain: &str, page: u32) -> Result<Vec<Record>> {
    publications_search(ctx, domain, page, "").await
}

pub async fn publications_search(
    ctx: &Ctx,
    domain: &str,
    page: u32,
    keyword: &str,
) -> Result<Vec<Record>> {
    let mut params = vec![("page", page.max(1).to_string())];
    let kw = keyword.trim();
    if !kw.is_empty() {
        params.push(("keyword", kw.to_string()));
    }
    let url = with_key(ctx, &format!("domain/{domain}/publication"), &params)?;
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("data")
        .and_then(|d| d.get(1))
        .and_then(|x| x.as_array())
    {
        for p in arr {
            let title = p
                .get("title")
                .and_then(|x| x.as_str())
                .unwrap_or("Publikasi BPS")
                .to_string();
            let mut r = Record::new("bps", Kind::Gov, title);
            if let Some(id) = p.get("pub_id") {
                r.source_ids
                    .push(("bps".into(), id.to_string().trim_matches('"').to_string()));
            }
            r.abstract_ = p
                .get("abstract")
                .and_then(|x| x.as_str())
                .map(|s| crate::rss::strip_html(s).chars().take(600).collect());
            r.date = p
                .get("rl_date")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            r.year = crate::util::safe_year(r.date.as_deref());
            if let Some(url) = p.get("pdf").and_then(|x| x.as_str()) {
                r.urls.push(url.to_string());
                r.oa_locations.push(crate::model::OaLocation {
                    url: url.to_string(),
                    version: Some("published".into()),
                    license: None,
                    host: Some("bps".into()),
                    is_pdf: true,
                });
                r.oa_status = OaStatus::Diamond;
            }
            r.venue = Some("Badan Pusat Statistik".into());
            out.push(r);
        }
    }
    Ok(out)
}

/// Static tables list.
pub async fn static_tables(ctx: &Ctx, domain: &str) -> Result<Vec<Record>> {
    let url = with_key(ctx, &format!("domain/{domain}/statictable"), &[])?;
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("data")
        .and_then(|d| d.get(1))
        .and_then(|x| x.as_array())
    {
        for t in arr {
            let title = t
                .get("title")
                .and_then(|x| x.as_str())
                .unwrap_or("Tabel BPS")
                .to_string();
            let mut r = Record::new("bps", Kind::Dataset, title);
            if let Some(url) = t.get("excel").and_then(|x| x.as_str()) {
                r.urls.push(url.to_string());
            }
            r.venue = Some("Badan Pusat Statistik".into());
            r.date = t
                .get("updt_date")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            out.push(r);
        }
    }
    Ok(out)
}

fn filter_publications(recs: Vec<Record>, query: &str) -> Vec<Record> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .filter(|t| t.len() >= 3)
        .collect();
    if tokens.is_empty() {
        return recs;
    }
    recs.into_iter()
        .filter(|r| {
            let hay = format!(
                "{} {}",
                r.title.to_ascii_lowercase(),
                r.abstract_.as_deref().unwrap_or("").to_ascii_lowercase()
            );
            tokens.iter().any(|t| hay.contains(t))
        })
        .collect()
}

#[async_trait]
impl Provider for Bps {
    fn id(&self) -> &'static str {
        "bps"
    }
    fn kinds(&self) -> &'static [Kind] {
        DATASET
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::GroupBy]
    }
    fn ready(&self, ctx: &Ctx) -> bool {
        ctx.keys.get("bps").is_some()
    }
    fn key_service(&self) -> Option<&'static str> {
        Some("bps")
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let domain = q.filter("domain").unwrap_or("0000").to_string();
        let text = q.full_text();
        let recs = publications_search(ctx, &domain, q.page, &text).await?;
        Ok(filter_publications(recs, &text))
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        let _ = (id, ctx);
        Ok(None)
    }
}
