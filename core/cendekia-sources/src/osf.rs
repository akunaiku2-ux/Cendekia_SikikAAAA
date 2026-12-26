//! OSF API v2: preprints and study registrations/instruments.

use crate::util::str_at;
use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, qs, Ctx};
use crate::error::Result;
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Provider, Query, DATASET};

pub const BASE: &str = "https://api.osf.io/v2";

pub struct Osf;

fn map_node(n: &Value) -> Record {
    let attrs = n.get("attributes").cloned().unwrap_or_default();
    let title = str_at(&attrs, &["title"])
        .unwrap_or("OSF project")
        .to_string();
    let mut r = Record::new("osf", Kind::Dataset, title);
    let id = str_at(n, &["id"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("osf".into(), id.clone()));
        let path = str_at(n, &["links", "html"]).unwrap_or("");
        r.urls.push(if path.is_empty() {
            format!("https://osf.io/{id}")
        } else {
            path.to_string()
        });
    }
    r.abstract_ = str_at(&attrs, &["description"])
        .map(|s| crate::rss::strip_html(s).chars().take(600).collect());
    r.date = str_at(&attrs, &["date_created"]).map(|s| s.to_string());
    r.year = crate::util::safe_year(r.date.as_deref());
    let contribs = n
        .get("embeds")
        .and_then(|e| e.get("contributors"))
        .and_then(|c| {
            c.get("data")
                .and_then(|x| x.as_array())
                .or_else(|| c.as_array())
        });
    if let Some(contribs) = contribs {
        for c in contribs {
            let name = str_at(c, &["embeds", "users", "data", "attributes", "full_name"])
                .or_else(|| str_at(c, &["attributes", "full_name"]));
            if let Some(name) = name {
                r.authors.push(Author {
                    name: name.to_string(),
                    ..Default::default()
                });
            }
        }
    }
    r.venue = Some("OSF".into());
    r.oa_status = OaStatus::Diamond;
    r.oa_locations.push(OaLocation {
        url: r.urls.first().cloned().unwrap_or_default(),
        version: None,
        license: str_at(&attrs, &["node_license", "license_type"])
            .map(crate::license::license_id_from_url),
        host: Some("osf".into()),
        is_pdf: false,
    });
    r
}

pub async fn search_nodes(ctx: &Ctx, text: &str, size: u32) -> Result<Vec<Record>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let url = format!(
        "{BASE}/nodes/?{}",
        qs(&[
            ("filter[title]", text.to_string()),
            ("page[size]", size.clamp(1, 50).to_string()),
            ("embed", "contributors".to_string()),
        ])
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("data").and_then(|x| x.as_array()) {
        for n in arr {
            out.push(map_node(n));
        }
    }
    Ok(out)
}

pub async fn search_preprints(ctx: &Ctx, text: &str) -> Result<Vec<Record>> {
    let url = format!(
        "{BASE}/preprints/?{}",
        qs(&[
            ("filter[title]", text.to_string()),
            ("page[size]", "20".to_string())
        ])
    );
    let v = match fetch_json(ctx, &url, crate::cache::TTL_STATS).await {
        Ok(v) => v,
        Err(_) => return Ok(vec![]),
    };
    let mut out = Vec::new();
    if let Some(arr) = v.get("data").and_then(|x| x.as_array()) {
        for n in arr {
            let mut r = map_node(n);
            r.kind = Kind::Preprint;
            out.push(r);
        }
    }
    Ok(out)
}

#[async_trait]
impl Provider for Osf {
    fn id(&self) -> &'static str {
        "osf"
    }
    fn kinds(&self) -> &'static [Kind] {
        DATASET
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let mut a = search_nodes(ctx, &q.full_text(), q.page_size.clamp(1, 25)).await?;
        let mut b = search_preprints(ctx, &q.full_text())
            .await
            .unwrap_or_default();
        a.append(&mut b);
        Ok(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_json_api_embedded_contributors() {
        let node = serde_json::json!({
            "id": "abc12",
            "attributes": {
                "title": "Aceh Poverty Dataset",
                "description": "<p>Open data</p>",
                "date_created": "2024-05-01T00:00:00Z"
            },
            "links": {
                "html": "https://osf.io/abc12/"
            },
            "embeds": {
                "contributors": {
                    "data": [
                        {
                            "embeds": {
                                "users": {
                                    "data": {
                                        "attributes": {
                                            "full_name": "Siti Aminah"
                                        }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let rec = map_node(&node);
        assert_eq!(rec.authors.len(), 1);
        assert_eq!(rec.authors[0].name, "Siti Aminah");
        assert_eq!(rec.year, Some(2024));
    }
}
