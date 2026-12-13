//! Zenodo REST API: records, files, related identifiers. Open, no key for reads.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, qs, Ctx};
use crate::error::Result;
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, DATASET};
use crate::util::str_at;

pub const BASE: &str = "https://zenodo.org/api";

pub struct Zenodo;

fn map_record(hit: &Value) -> Record {
    let md = hit.get("metadata").cloned().unwrap_or_default();
    let title = str_at(&md, &["title"]).unwrap_or("Untitled").to_string();
    let mut r = Record::new("zenodo", Kind::Dataset, title);
    let id = hit
        .get("id")
        .map(|x| x.to_string().trim_matches('"').to_string())
        .unwrap_or_default();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("zenodo".into(), id.clone()));
        r.urls.push(format!("https://zenodo.org/records/{id}"));
    }
    if let Some(doi) = str_at(&md, &["doi"]) {
        r.doi = crate::normalize::norm_doi(doi);
    }
    r.year = crate::util::safe_year(str_at(&md, &["publication_date"]));
    r.date = str_at(&md, &["publication_date"]).map(|s| s.to_string());
    r.abstract_ = str_at(&md, &["description"])
        .map(|s| crate::rss::strip_html(s).chars().take(600).collect());
    r.license = md
        .get("license")
        .and_then(|l| l.get("id"))
        .and_then(|x| x.as_str())
        .map(|s| crate::license::license_id_from_url(s));
    if let Some(arr) = md.get("creators").and_then(|x| x.as_array()) {
        for c in arr {
            if let Some(name) = str_at(c, &["name"]) {
                r.authors.push(Author {
                    name: name.to_string(),
                    affiliation: str_at(c, &["affiliation"]).map(|s| s.to_string()),
                    orcid: str_at(c, &["orcid"]).map(|s| s.to_string()),
                    ..Default::default()
                });
            }
        }
    }
    if let Some(files) = hit.get("files").and_then(|x| x.as_array()) {
        for f in files.iter().take(3) {
            if let Some(link) = str_at(f, &["links", "self"]) {
                r.urls.push(link.to_string());
                r.oa_locations.push(OaLocation {
                    url: link.to_string(),
                    version: Some("published".into()),
                    license: r.license.clone(),
                    host: Some("zenodo".into()),
                    is_pdf: link.to_ascii_lowercase().ends_with(".pdf"),
                });
            }
        }
    }
    r.subjects = md
        .get("keywords")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    r.oa_status = OaStatus::Diamond;
    r
}

pub async fn search(
    ctx: &Ctx,
    text: &str,
    size: u32,
    kind_filter: Option<&str>,
) -> Result<Vec<Record>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut pairs = vec![
        ("q", text.to_string()),
        ("size", size.clamp(1, 50).to_string()),
        ("sort", "mostrecent".to_string()),
    ];
    if let Some(k) = kind_filter {
        pairs.push(("type", k.to_string()));
    }
    let url = format!(
        "{BASE}/records?{}",
        qs(&pairs
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect::<Vec<_>>())
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("hits")
        .and_then(|h| h.get("hits"))
        .and_then(|x| x.as_array())
    {
        for h in arr {
            out.push(map_record(h));
        }
    }
    Ok(out)
}

/// Instruments/scales preset search (F31).
pub async fn search_instruments(ctx: &Ctx, topic: &str) -> Result<Vec<Record>> {
    let q = format!("\"{topic}\" AND (validation OR adaptation OR validity OR \"Indonesian version\" OR kuesioner OR skala)");
    search(ctx, &q, 15, None).await
}

pub async fn get(ctx: &Ctx, id: &str) -> Result<Option<Record>> {
    match fetch_json(
        ctx,
        &format!("{BASE}/records/{id}"),
        crate::cache::TTL_STATS,
    )
    .await
    {
        Ok(v) => Ok(Some(map_record(&v))),
        Err(_) => Ok(None),
    }
}

#[async_trait]
impl Provider for Zenodo {
    fn id(&self) -> &'static str {
        "zenodo"
    }
    fn kinds(&self) -> &'static [Kind] {
        DATASET
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::LookupById]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(ctx, &q.full_text(), q.page_size.clamp(1, 40), None).await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Local(x) => get(ctx, x).await,
            _ => Ok(None),
        }
    }
}
