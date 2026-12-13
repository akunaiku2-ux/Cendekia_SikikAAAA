//! Open Access Button discovery API. The public API is best-effort; when it is
//! unavailable the access resolver continues with the remaining steps (F10 order).
//! Endpoint is documented as https://api.openaccessbutton.org/find?id=

use async_trait::async_trait;

use crate::ctx::{fetch_json, json_str, Ctx};
use crate::error::Result;
use crate::model::{Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, ARTICLE};

pub const BASE: &str = "https://api.openaccessbutton.org";

pub struct OpenAccessButton;

#[derive(Debug, Clone, Default)]
pub struct OabHit {
    pub url: String,
    pub license: Option<String>,
}

pub async fn find(
    ctx: &Ctx,
    doi: Option<&str>,
    url: Option<&str>,
    title: Option<&str>,
) -> Result<Option<OabHit>> {
    let mut q = Vec::new();
    if let Some(d) = doi {
        q.push(format!(
            "doi={}",
            percent_encoding::utf8_percent_encode(d, percent_encoding::NON_ALPHANUMERIC)
        ));
    } else if let Some(u) = url {
        q.push(format!(
            "url={}",
            percent_encoding::utf8_percent_encode(u, percent_encoding::NON_ALPHANUMERIC)
        ));
    } else if let Some(t) = title {
        q.push(format!(
            "title={}",
            percent_encoding::utf8_percent_encode(t, percent_encoding::NON_ALPHANUMERIC)
        ));
    } else {
        return Ok(None);
    }
    let req = format!("{BASE}/find?{}", q.join("&"));
    let v = match fetch_json(ctx, &req, crate::cache::TTL_METADATA).await {
        Ok(v) => v,
        Err(_) => return Ok(None),
    };
    let url = json_str(&v, &["data", "url"]).or_else(|| json_str(&v, &["url"]));
    Ok(url.map(|u| OabHit {
        url: u.to_string(),
        license: json_str(&v, &["data", "license"]).map(|s| crate::license::license_id_from_url(s)),
    }))
}

#[async_trait]
impl Provider for OpenAccessButton {
    fn id(&self) -> &'static str {
        "open_access_button"
    }
    fn kinds(&self) -> &'static [Kind] {
        ARTICLE
    }
    fn capabilities(&self) -> Caps {
        &[Cap::LookupById, Cap::OaLocations]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let _ = (q, ctx);
        Ok(vec![])
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Doi(d) => {
                let hit = find(ctx, Some(d), None, None).await?;
                Ok(hit.map(|h| {
                    let mut r = Record::new("open_access_button", Kind::Article, d.to_string());
                    r.doi = crate::normalize::norm_doi(d);
                    r.oa_status = OaStatus::Green;
                    r.oa_locations.push(OaLocation {
                        url: h.url,
                        version: None,
                        license: h.license,
                        host: Some("open_access_button".into()),
                        is_pdf: false,
                    });
                    r
                }))
            }
            _ => Ok(None),
        }
    }
}
