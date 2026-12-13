//! DataCite REST: DOIs for datasets/software, relatedIdentifiers (F31 citation trail).

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, json_str, qs, Ctx};
use crate::error::Result;
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, DATASET};
use crate::util::str_at;

pub const BASE: &str = "https://api.datacite.org";

pub struct DataCite;

fn map_doi_attrs(a: &Value) -> Record {
    let attrs = a.get("attributes").cloned().unwrap_or_default();
    let title = attrs
        .get("titles")
        .and_then(|x| x.as_array())
        .and_then(|x| x.first())
        .and_then(|t| str_at(t, &["title"]))
        .unwrap_or("Untitled")
        .to_string();
    let mut r = Record::new("datacite", Kind::Dataset, title);
    let doi = str_at(&attrs, &["doi"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = doi.clone();
    if !doi.is_empty() {
        r.doi = crate::normalize::norm_doi(&doi);
        r.source_ids.push(("datacite".into(), doi.clone()));
        r.urls.push(format!("https://doi.org/{doi}"));
    }
    r.year = attrs
        .get("publicationYear")
        .and_then(|x| x.as_i64())
        .map(|y| y as i32);
    r.abstract_ = attrs
        .get("descriptions")
        .and_then(|x| x.as_array())
        .and_then(|a| {
            a.iter()
                .find(|d| str_at(d, &["descriptionType"]) == Some("Abstract"))
        })
        .and_then(|d| str_at(d, &["description"]))
        .map(|s| crate::rss::strip_html(s).chars().take(600).collect());
    r.license = attrs
        .get("rightsList")
        .and_then(|x| x.as_array())
        .and_then(|a| a.first())
        .and_then(|l| str_at(l, &["rightsUri"]).or_else(|| str_at(l, &["rights"])))
        .map(|s| crate::license::license_id_from_url(s));
    if let Some(auths) = attrs.get("creators").and_then(|x| x.as_array()) {
        for c in auths {
            if let Some(name) = str_at(c, &["name"]) {
                r.authors.push(Author {
                    name: crate::license::normalize_creator(name),
                    orcid: str_at(c, &["nameIdentifiers", "0", "nameIdentifier"])
                        .filter(|s| s.contains("orcid"))
                        .map(|s| s.to_string()),
                    ..Default::default()
                });
            }
        }
    }
    r.venue = str_at(&attrs, &["publisher"]).map(|s| s.to_string());
    r.subjects = attrs
        .get("subjects")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| str_at(s, &["subject"]).map(|x| x.to_string()))
                .collect()
        })
        .unwrap_or_default();
    r.oa_status = OaStatus::Diamond;
    if let Some(urls) = attrs.get("url") {
        if let Some(u) = urls.as_str() {
            r.oa_locations.push(OaLocation {
                url: u.to_string(),
                version: None,
                license: r.license.clone(),
                host: Some("datacite".into()),
                is_pdf: false,
            });
        }
    }
    r
}

pub async fn search(ctx: &Ctx, text: &str, size: u32) -> Result<Vec<Record>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let url = format!(
        "{BASE}/dois?{}",
        qs(&[
            ("query", text.to_string()),
            ("page[size]", size.clamp(1, 50).to_string())
        ])
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("data").and_then(|x| x.as_array()) {
        for a in arr {
            out.push(map_doi_attrs(a));
        }
    }
    Ok(out)
}

/// Who uses this dataset (F31): relatedIdentifiers of type References/Cites.
pub async fn related(ctx: &Ctx, doi: &str) -> Result<Vec<Record>> {
    let url = format!(
        "{BASE}/dois/{}",
        percent_encoding::utf8_percent_encode(doi, percent_encoding::NON_ALPHANUMERIC)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    let attrs = v
        .get("data")
        .and_then(|d| d.get("attributes"))
        .cloned()
        .unwrap_or_default();
    if let Some(rels) = attrs.get("relatedIdentifiers").and_then(|x| x.as_array()) {
        for rel in rels {
            if let Some(id) = str_at(rel, &["relatedIdentifier"]) {
                if json_str(rel, &["relatedIdentifierType"]) == Some("DOI") {
                    let mut r = Record::new("datacite", Kind::Dataset, id.to_string());
                    r.doi = crate::normalize::norm_doi(id);
                    r.abstract_ = str_at(rel, &["relationType"]).map(|s| format!("Relasi: {s}"));
                    out.push(r);
                }
            }
        }
    }
    Ok(out)
}

#[async_trait]
impl Provider for DataCite {
    fn id(&self) -> &'static str {
        "datacite"
    }
    fn kinds(&self) -> &'static [Kind] {
        DATASET
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::LookupById]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(ctx, &q.full_text(), q.page_size.clamp(1, 40)).await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Doi(d) => {
                let url = format!("{BASE}/dois/{d}");
                match fetch_json(ctx, &url, crate::cache::TTL_STATS).await {
                    Ok(v) => Ok(v.get("data").map(map_doi_attrs)),
                    Err(_) => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }
}
