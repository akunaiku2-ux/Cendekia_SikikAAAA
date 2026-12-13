//! data.go.id CKAN portal: package_search, package_show. Open API.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, json_str, qs, Ctx};
use crate::error::Result;
use crate::model::{Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Provider, Query, DATASET};

/// CKAN endpoints: national portal plus a fallback mirror.
pub const PORTALS: &[&str] = &["https://data.go.id", "https://katalog.data.go.id"];

pub struct DataGoId;

fn map_dataset(pkg: &Value) -> Record {
    let title = json_str(pkg, &["title"])
        .or_else(|| json_str(pkg, &["name"]))
        .unwrap_or("Dataset")
        .to_string();
    let mut r = Record::new("data_go_id", Kind::Dataset, title);
    let id = json_str(pkg, &["id"])
        .or_else(|| json_str(pkg, &["name"]))
        .unwrap_or_default()
        .to_string();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("data_go_id".into(), id));
    }
    r.abstract_ =
        json_str(pkg, &["notes"]).map(|s| crate::rss::strip_html(s).chars().take(600).collect());
    r.date = json_str(pkg, &["metadata_modified"]).map(|s| s.to_string());
    r.year = crate::util::safe_year(r.date.as_deref());
    if let Some(org) = json_str(pkg, &["organization", "title"]) {
        r.venue = Some(org.to_string());
    }
    if let Some(lic) = json_str(pkg, &["license_title"]).filter(|s| !s.is_empty()) {
        r.license = Some(crate::license::license_id_from_url(lic));
    }
    r.subjects = pkg
        .get("tags")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| json_str(t, &["name"]).map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    if let Some(res) = pkg.get("resources").and_then(|x| x.as_array()) {
        for rs in res.iter().take(3) {
            if let Some(url) = json_str(rs, &["url"]) {
                if url.is_empty() {
                    continue;
                }
                let fmt = json_str(rs, &["format"]).unwrap_or("").to_ascii_uppercase();
                let is_pdf = fmt.contains("PDF");
                r.urls.push(url.to_string());
                r.oa_locations.push(OaLocation {
                    url: url.to_string(),
                    version: None,
                    license: json_str(rs, &["license"])
                        .map(|s| crate::license::license_id_from_url(s)),
                    host: Some(if fmt.is_empty() {
                        "ckan".to_string()
                    } else {
                        fmt
                    }),
                    is_pdf,
                });
            }
        }
    }
    r.oa_status = OaStatus::Diamond;
    r
}

fn portal_attempt_url(portal: &str, path: &str) -> String {
    format!("{portal}/api/3/action/{path}")
}

pub async fn package_search(ctx: &Ctx, text: &str, rows: u32) -> Result<Vec<Record>> {
    let mut last_err = None;
    for portal in PORTALS {
        let url = format!(
            "{}?{}",
            portal_attempt_url(portal, "package_search"),
            qs(&[
                ("q", text.to_string()),
                ("rows", rows.clamp(1, 50).to_string())
            ])
        );
        match fetch_json(ctx, &url, crate::cache::TTL_STATS).await {
            Ok(v) => {
                let mut out = Vec::new();
                if let Some(arr) = v
                    .get("result")
                    .and_then(|r| r.get("results"))
                    .and_then(|x| x.as_array())
                {
                    for p in arr {
                        out.push(map_dataset(p));
                    }
                }
                return Ok(out);
            }
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or(crate::error::Error::NotFound))
}

/// Datasets per organisation for region filters (F08).
pub async fn organization_list(ctx: &Ctx) -> Result<Vec<String>> {
    let url = portal_attempt_url(PORTALS[0], "organization_list");
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    Ok(v.get("result")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default())
}

#[async_trait]
impl Provider for DataGoId {
    fn id(&self) -> &'static str {
        "data_go_id"
    }
    fn kinds(&self) -> &'static [Kind] {
        DATASET
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        package_search(ctx, &q.full_text(), q.page_size.clamp(1, 30)).await
    }
}
