//! Unpaywall API: `/v2/{doi}?email=` returns OA locations. Email is required by policy;
//! when the user has not set one we disable the source rather than guess.

use async_trait::async_trait;

use crate::ctx::{fetch_json, Ctx};
use crate::error::{Error, Result};
use crate::model::{Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query};
use crate::util::str_at;

pub const BASE: &str = "https://api.unpaywall.org/v2";

pub struct Unpaywall;

#[derive(Debug, Clone, Default)]
pub struct UnpaywallData {
    pub is_oa: bool,
    pub oa_status: Option<String>,
    pub best: Option<OaLocation>,
    pub all: Vec<OaLocation>,
    pub journal: Option<String>,
    pub publisher: Option<String>,
    pub license: Option<String>,
    pub year: Option<i32>,
    pub title: Option<String>,
}

pub async fn by_doi(ctx: &Ctx, doi: &str) -> Result<Option<UnpaywallData>> {
    let email = ctx
        .keys
        .get("email")
        .ok_or(Error::KeyMissing { service: "email" })?;
    let url = format!(
        "{BASE}/{doi}?email={}",
        percent_encoding::utf8_percent_encode(email, percent_encoding::NON_ALPHANUMERIC)
    );
    let v = match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
        Ok(v) => v,
        Err(Error::NotFound) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut d = UnpaywallData {
        is_oa: v.get("is_oa").and_then(|x| x.as_bool()).unwrap_or(false),
        oa_status: str_at(&v, &["oa_status"]).map(|s| s.to_string()),
        journal: str_at(&v, &["journal_name"]).map(|s| s.to_string()),
        publisher: str_at(&v, &["publisher"]).map(|s| s.to_string()),
        year: v.get("year").and_then(|x| x.as_i64()).map(|y| y as i32),
        title: str_at(&v, &["title"]).map(|s| s.to_string()),
        license: str_at(&v, &["best_oa_location", "license"])
            .map(|s| crate::license::license_id_from_url(s)),
        ..Default::default()
    };
    if let Some(arr) = v.get("oa_locations").and_then(|x| x.as_array()) {
        for l in arr.iter().take(8) {
            let url = str_at(l, &["url_for_pdf"]).or_else(|| str_at(l, &["url"]));
            let Some(url) = url else { continue };
            d.all.push(OaLocation {
                url: url.to_string(),
                version: str_at(l, &["version"]).map(|s| s.to_string()),
                license: str_at(l, &["license"]).map(|s| crate::license::license_id_from_url(s)),
                host: str_at(l, &["host_type"]).map(|s| s.to_string()),
                is_pdf: str_at(l, &["url_for_pdf"])
                    .map(|u| u == url)
                    .unwrap_or(false),
            });
        }
    }
    if let Some(b) = v.get("best_oa_location") {
        let url = str_at(b, &["url_for_pdf"]).or_else(|| str_at(b, &["url"]));
        if let Some(url) = url {
            d.best = Some(OaLocation {
                url: url.to_string(),
                version: str_at(b, &["version"]).map(|s| s.to_string()),
                license: str_at(b, &["license"]).map(|s| crate::license::license_id_from_url(s)),
                host: str_at(b, &["host_type"]).map(|s| s.to_string()),
                is_pdf: str_at(b, &["url_for_pdf"])
                    .map(|u| u == url)
                    .unwrap_or(false),
            });
        }
    }
    Ok(Some(d))
}

fn to_record(doi: &str, d: &UnpaywallData) -> Record {
    let mut r = Record::new(
        "unpaywall",
        Kind::Article,
        d.title.clone().unwrap_or_else(|| doi.to_string()),
    );
    r.doi = crate::normalize::norm_doi(doi);
    r.year = d.year;
    r.venue = d.journal.clone().or_else(|| d.publisher.clone());
    r.license = d.license.clone();
    r.oa_status = d
        .oa_status
        .as_deref()
        .map(OaStatus::parse)
        .unwrap_or(OaStatus::Unknown);
    if let Some(b) = &d.best {
        r.oa_locations.push(b.clone());
    }
    r.oa_locations.extend(d.all.clone());
    r.source_ids.push(("unpaywall".into(), doi.to_string()));
    r
}

#[async_trait]
impl Provider for Unpaywall {
    fn id(&self) -> &'static str {
        "unpaywall"
    }
    fn kinds(&self) -> &'static [Kind] {
        &[Kind::Article]
    }
    fn capabilities(&self) -> Caps {
        &[Cap::LookupById, Cap::OaLocations]
    }
    fn ready(&self, ctx: &Ctx) -> bool {
        ctx.keys.get("email").is_some()
    }
    fn key_service(&self) -> Option<&'static str> {
        Some("email")
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let _ = (q, ctx);
        Ok(vec![])
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Doi(d) => Ok(by_doi(ctx, d).await?.map(|x| to_record(d, &x))),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_keeps_provenance() {
        let d = UnpaywallData {
            is_oa: true,
            oa_status: Some("gold".into()),
            best: Some(OaLocation {
                url: "https://x.org/a.pdf".into(),
                is_pdf: true,
                ..Default::default()
            }),
            title: Some("T".into()),
            ..Default::default()
        };
        let r = to_record("10.1/abc", &d);
        assert_eq!(r.oa_status, OaStatus::Gold);
        assert_eq!(r.oa_locations[0].url, "https://x.org/a.pdf");
    }
}
