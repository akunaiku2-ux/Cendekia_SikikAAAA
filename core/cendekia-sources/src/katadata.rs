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
                        if let Some(url) = p.get("url").and_then(|x| x.as_str()) {
                            r.urls.push(url.to_string());
                        } else {
                            r.urls.push(format!(
                                "{portal}/dataset/{}",
                                p.get("name").and_then(|x| x.as_str()).unwrap_or("")
                            ));
                        }
                        r.venue = Some(portal.to_string());
                        r.oa_status = crate::model::OaStatus::Diamond;
                        out.push(r);
                    }
                }
            }
        }
        Ok(out)
    }
}
