//! Katadata's open dataset catalogue plus a couple of public CKAN portals used to
//! broaden Indonesian dataset coverage. Only CKAN APIs (public, documented).

use async_trait::async_trait;

use crate::ctx::Ctx;
use crate::error::Result;
use crate::model::Kind;
use crate::provider::{Cap, Caps, Provider, Query, DATASET};

pub const PORTALS: &[&str] = &[
    "https://data.katadata.co.id",
    "https://data.jabarprov.go.id",
];

pub struct Katadata;

pub fn parse_ckan_response(portal: &str, v: &serde_json::Value) -> Vec<crate::model::Record> {
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("result")
        .and_then(|r| r.get("results"))
        .and_then(|x| x.as_array())
    {
        for p in arr {
            let mut r = crate::model::Record::new(
                "katadata",
                Kind::Dataset,
                p.get("title")
                    .and_then(|x| x.as_str())
                    .unwrap_or("Dataset")
                    .to_string(),
            );
            let url = p
                .get("url")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|u| !u.is_empty());
            let slug = p
                .get("name")
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|n| !n.is_empty());
            if let Some(url) = url {
                r.urls.push(url.to_string());
            } else if let Some(name) = slug {
                r.urls.push(format!("{portal}/dataset/{name}"));
            }
            r.venue = Some(portal.to_string());
            r.oa_status = crate::model::OaStatus::Diamond;
            out.push(r);
        }
    }
    out
}

#[async_trait]
impl Provider for Katadata {
    fn id(&self) -> &'static str {
        "katadata"
    }
    fn kinds(&self) -> &'static [Kind] {
        DATASET
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<crate::model::Record>> {
        let mut out = Vec::new();
        for portal in PORTALS {
            let url = format!(
                "{portal}/api/3/action/package_search?q={}&rows={}",
                percent_encoding::utf8_percent_encode(
                    &q.full_text(),
                    percent_encoding::NON_ALPHANUMERIC
                ),
                10
            );
            if let Ok(v) = crate::ctx::fetch_json(ctx, &url, crate::cache::TTL_STATS).await {
                out.extend(parse_ckan_response(portal, &v));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_ckan_url_falls_back_to_dataset_slug() {
        let payload = serde_json::json!({
            "result": {
                "results": [
                    {
                        "title": "Kemiskinan Jawa Barat",
                        "name": "kemiskinan-jabar",
                        "url": "   "
                    },
                    {
                        "title": "Direct Link",
                        "name": "direct-link",
                        "url": "https://data.katadata.co.id/d/1"
                    }
                ]
            }
        });
        let recs = parse_ckan_response("https://data.jabarprov.go.id", &payload);
        assert_eq!(recs.len(), 2);
        let u0 = recs[0].urls.first().map(String::as_str);
        assert_eq!(
            u0,
            Some("https://data.jabarprov.go.id/dataset/kemiskinan-jabar")
        );
        let u1 = recs[1].urls.first().map(String::as_str);
        assert_eq!(u1, Some("https://data.katadata.co.id/d/1"));
    }
}
