//! Harvard Dataverse Search API: datasets and files. Open.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, qs, Ctx};
use crate::error::Result;
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Provider, Query, DATASET};
use crate::util::str_at;

pub const BASE: &str = "https://dataverse.harvard.edu/api";

pub struct Dataverse;

fn map_item(it: &Value) -> Record {
    let name = str_at(it, &["name"]).unwrap_or("Dataset").to_string();
    let mut r = Record::new("dataverse", Kind::Dataset, name);
    let id = it
        .get("global_id")
        .and_then(|x| x.as_str())
        .or_else(|| it.get("id").and_then(|x| x.as_str()).map(|_| ""))
        .unwrap_or("")
        .to_string();
    if !id.is_empty() {
        r.doi = crate::normalize::norm_doi(&id);
        r.source_ids.push(("dataverse".into(), id.clone()));
        if let Some(d) = &r.doi {
            r.urls.push(format!("https://doi.org/{d}"));
        }
    }
    r.abstract_ = it
        .get("description")
        .and_then(|x| x.as_str())
        .map(|s| crate::rss::strip_html(s).chars().take(600).collect());
    r.date = it
        .get("published_at")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    r.year = crate::util::safe_year(r.date.as_deref());
    if let Some(a) = it.get("authors").and_then(|x| x.as_array()) {
        for x in a {
            if let Some(n) = x.as_str() {
                r.authors.push(Author {
                    name: n.to_string(),
                    ..Default::default()
                });
            }
        }
    }
    r.venue = str_at(it, &["publisher"]).map(|s| s.to_string());
    if let Some(files) = it.get("files").and_then(|x| x.as_array()) {
        for f in files.iter().take(2) {
            if let Some(fid) = f.get("id") {
                let url = format!("{BASE}/access/datafile/{fid}");
                r.oa_locations.push(OaLocation {
                    url: url.clone(),
                    version: None,
                    license: None,
                    host: Some("dataverse".into()),
                    is_pdf: false,
                });
                r.urls.push(url);
            }
        }
    }
    r.oa_status = OaStatus::Diamond;
    r
}

pub async fn search(ctx: &Ctx, text: &str, per_page: u32) -> Result<Vec<Record>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let url = format!(
        "{BASE}/search?{}",
        qs(&[
            ("q", text.to_string()),
            ("type", "dataset".to_string()),
            ("per_page", per_page.clamp(1, 50).to_string())
        ])
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("data")
        .and_then(|d| d.get("items"))
        .and_then(|x| x.as_array())
    {
        for it in arr {
            out.push(map_item(it));
        }
    }
    Ok(out)
}

#[async_trait]
impl Provider for Dataverse {
    fn id(&self) -> &'static str {
        "dataverse"
    }
    fn kinds(&self) -> &'static [Kind] {
        DATASET
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(ctx, &q.full_text(), q.page_size.clamp(1, 40)).await
    }
}
