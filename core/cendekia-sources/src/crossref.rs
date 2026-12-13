//! Crossref REST: works, bibliographic query, peer-review, updates/retractions, licenses,
//! funders and links. Metadata is free; a polite `mailto` is recommended.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, json_get, qs, Ctx};
use crate::error::{Error, Result};
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, ASSORTED};
use crate::util::{num_at, str_at, string_list};

pub const BASE: &str = "https://api.crossref.org";

pub struct Crossref;

fn mailto(ctx: &Ctx) -> String {
    ctx.keys
        .get("email")
        .map(|e| {
            format!(
                "mailto={}",
                percent_encoding::utf8_percent_encode(e, percent_encoding::NON_ALPHANUMERIC)
            )
        })
        .unwrap_or_default()
}

fn map_item(item: &Value) -> Record {
    let title = string_list(item.get("title").unwrap_or(&Value::Null))
        .into_iter()
        .next()
        .unwrap_or_else(|| "Untitled".into());
    let mut r = Record::new("crossref", Kind::Article, title);
    let doi = str_at(item, &["DOI"]).unwrap_or_default().to_string();
    r.doi = crate::normalize::norm_doi(&doi);
    r.provenance[0].external_id = doi.clone();
    if !doi.is_empty() {
        r.source_ids.push(("crossref".into(), doi.clone()));
        r.urls.push(format!("https://doi.org/{doi}"));
    }
    r.year = json_get(item, &["published", "date-parts", "0", "0"])
        .and_then(|x| x.as_i64())
        .map(|y| y as i32)
        .or_else(|| {
            json_get(item, &["issued", "date-parts", "0", "0"])
                .and_then(|x| x.as_i64())
                .map(|y| y as i32)
        })
        .or_else(|| num_at(item, &["created", "date-time"]).map(|f| f as i32));
    if r.year.is_none() {
        r.year = str_at(item, &["issued", "date-parts", "0"]).and_then(|_| None);
        if let Some(arr) = json_get(item, &["issued", "date-parts"])
            .and_then(|x| x.as_array())
            .and_then(|x| x.first())
            .and_then(|x| x.as_array())
        {
            r.year = arr.first().and_then(|y| y.as_i64()).map(|y| y as i32);
        }
    }
    r.date = json_get(item, &["issued", "date-parts", "0"])
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_i64())
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join("-")
        });
    if let Some(auths) = item.get("author").and_then(|x| x.as_array()) {
        for a in auths {
            let name = match (str_at(a, &["given"]), str_at(a, &["family"])) {
                (Some(g), Some(f)) => format!("{g} {f}"),
                (_, Some(f)) => f.to_string(),
                (Some(g), _) => g.to_string(),
                _ => continue,
            };
            let aff = a
                .get("affiliation")
                .and_then(|x| x.as_array())
                .and_then(|x| x.first())
                .and_then(|x| x.get("name"))
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            r.authors.push(Author {
                name,
                orcid: str_at(a, &["ORCID"]).map(|s| s.to_string()),
                affiliation: aff,
                country: None,
                email: None,
            });
        }
    }
    r.venue = string_list(item.get("container-title").unwrap_or(&Value::Null))
        .into_iter()
        .next();
    r.issn = string_list(item.get("ISSN").unwrap_or(&Value::Null));
    if let Some(pub_name) = str_at(item, &["publisher"]) {
        if !pub_name.is_empty() && r.venue.is_none() {
            r.venue = Some(pub_name.to_string());
        }
    }
    if let Some(ab) = str_at(item, &["abstract"]) {
        r.abstract_ = Some(crate::rss::strip_html(ab));
    }
    if let Some(subj) = item.get("subject").and_then(|x| x.as_array()) {
        r.subjects = subj
            .iter()
            .filter_map(|s| s.as_str().map(|s| s.to_string()))
            .collect();
    }
    r.citation_count = json_get(item, &["is-referenced-by-count"]).and_then(|x| x.as_i64());
    r.license = item
        .get("license")
        .and_then(|x| x.as_array())
        .and_then(|x| x.first())
        .and_then(|l| str_at(l, &["URL"]))
        .map(|u| crate::license::license_id_from_url(u));
    if let Some(links) = item.get("link").and_then(|x| x.as_array()) {
        for l in links {
            if let Some(url) = str_at(l, &["URL"]) {
                if str_at(l, &["content-type"])
                    .map(|c| c.contains("pdf"))
                    .unwrap_or(false)
                {
                    r.oa_locations.push(OaLocation {
                        url: url.to_string(),
                        version: str_at(l, &["content-version"]).map(|s| s.to_string()),
                        license: None,
                        host: Some("crossref-link".into()),
                        is_pdf: true,
                    });
                }
            }
        }
    }
    if let Some(f) = item.get("funder").and_then(|x| x.as_array()) {
        r.funders = f
            .iter()
            .filter_map(|x| str_at(x, &["name"]).map(|s| s.to_string()))
            .collect();
    }
    if item.get("update-to").is_some() || item.get("updated-by").is_some() {
        let updates = item
            .get("update-to")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        if updates.iter().any(|u| {
            str_at(u, &["type"])
                .map(|t| t == "retraction")
                .unwrap_or(false)
        }) {
            r.is_retracted = Some(true);
            r.retraction_info = Some(
                "Pemberitahuan retraksi ditemukan di Crossref / retraction notice in Crossref"
                    .into(),
            );
        }
    }
    if r.oa_locations.is_empty() {
        r.oa_status = OaStatus::Unknown;
    } else {
        r.oa_status = OaStatus::Green;
    }
    r.lang = None;
    r
}

fn type_filter(kinds: &[Kind]) -> Option<&'static str> {
    if kinds.contains(&Kind::Book) && kinds.len() == 1 {
        Some("book")
    } else if kinds.contains(&Kind::Thesis) && kinds.len() == 1 {
        Some("dissertation")
    } else if kinds.contains(&Kind::Dataset) && kinds.len() == 1 {
        Some("dataset")
    } else {
        None
    }
}

pub async fn search_works(
    ctx: &Ctx,
    text: &str,
    page: u32,
    rows: u32,
    kinds: &[Kind],
    year_from: Option<i32>,
    year_to: Option<i32>,
) -> Result<(Vec<Record>, u64)> {
    let mut pairs = vec![
        ("query.bibliographic".to_string(), text.to_string()),
        ("rows".to_string(), rows.clamp(1, 50).to_string()),
        ("offset".to_string(), ((page.max(1) - 1) * rows) .to_string()),
        ("select".to_string(), "DOI,title,author,issued,published,container-title,ISSN,publisher,abstract,subject,is-referenced-by-count,license,link,funder,update-to,updated-by,type".to_string()),
    ];
    if let Some(t) = type_filter(kinds) {
        pairs.push(("filter".to_string(), format!("type:{t}")));
    }
    let mut filters = Vec::new();
    if let Some(y) = year_from {
        filters.push(format!("from-pub-date:{y}-01-01"));
    }
    if let Some(y) = year_to {
        filters.push(format!("until-pub-date:{y}-12-31"));
    }
    if !filters.is_empty() {
        let existing = pairs
            .iter()
            .find(|(k, _)| k == "filter")
            .map(|(_, v)| format!("{v},"))
            .unwrap_or_default();
        pairs.retain(|(k, _)| k != "filter");
        pairs.push((
            "filter".to_string(),
            format!("{existing}{}", filters.join(",")),
        ));
    }
    let m = mailto(ctx);
    if !m.is_empty() {
        pairs.push((
            "mailto".to_string(),
            m.trim_start_matches("mailto=").to_string(),
        ));
    }
    let url = format!(
        "{BASE}/works?{}",
        qs(&pairs
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect::<Vec<_>>())
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    let total = json_get(&v, &["message", "total-results"])
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    if let Some(items) = v
        .get("message")
        .and_then(|m| m.get("items"))
        .and_then(|x| x.as_array())
    {
        for it in items {
            out.push(map_item(it));
        }
    }
    Ok((out, total))
}

pub async fn get_work(ctx: &Ctx, doi: &str) -> Result<Option<Record>> {
    let url = format!("{BASE}/works/{doi}");
    match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
        Ok(v) => Ok(Some(map_item(v.get("message").unwrap_or(&Value::Null)))),
        Err(Error::NotFound) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Retraction/correction notices attached to a DOI (F13).
#[derive(Debug, Clone, Default)]
pub struct UpdateNotice {
    pub kind: String,
    pub doi: String,
    pub date: Option<String>,
    pub source: Option<String>,
}

pub async fn updates_for(ctx: &Ctx, doi: &str) -> Result<Vec<UpdateNotice>> {
    let url = format!("{BASE}/works/{doi}");
    let v = match fetch_json(ctx, &url, crate::cache::TTL_RETRACTION).await {
        Ok(v) => v,
        Err(Error::NotFound) => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let msg = v.get("message").cloned().unwrap_or_default();
    let mut out = Vec::new();
    for key in ["updated-by", "update-to"] {
        if let Some(arr) = msg.get(key).and_then(|x| x.as_array()) {
            for u in arr {
                let kind = str_at(u, &["type"]).unwrap_or("unknown").to_string();
                let d = str_at(u, &["DOI"]).unwrap_or_default().to_string();
                let date = json_get(u, &["updated", "date-parts", "0", "0"])
                    .and_then(|x| x.as_i64())
                    .map(|y| format!("{y}"));
                out.push(UpdateNotice {
                    kind,
                    doi: d,
                    date,
                    source: str_at(u, &["source"]).map(|s| s.to_string()),
                });
            }
        }
    }
    Ok(out)
}

/// Journal info for F15: name, ISSNs, publisher, DOAJ flag via ISSN list.
pub async fn search_journals(ctx: &Ctx, text: &str) -> Result<Vec<Value>> {
    let url = format!(
        "{BASE}/journals?query={}&rows=10",
        percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    Ok(v.get("message")
        .and_then(|m| m.get("items"))
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default())
}

/// Peer-review works connected to a DOI (F18).
pub async fn peer_reviews_for(ctx: &Ctx, doi: &str) -> Result<Vec<Record>> {
    let url = format!("{BASE}/works?filter=relation.type:has-review,relation.object:{doi}&rows=10");
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(items) = v
        .get("message")
        .and_then(|m| m.get("items"))
        .and_then(|x| x.as_array())
    {
        for it in items {
            let mut r = map_item(it);
            r.kind = Kind::Other;
            out.push(r);
        }
    }
    Ok(out)
}

#[async_trait]
impl Provider for Crossref {
    fn id(&self) -> &'static str {
        "crossref"
    }
    fn kinds(&self) -> &'static [Kind] {
        ASSORTED
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::LookupById, Cap::Citations, Cap::Funders]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        if q.full_text().trim().is_empty() {
            return Ok(vec![]);
        }
        let (recs, _) = search_works(
            ctx,
            &q.full_text(),
            q.page,
            q.page_size.clamp(1, 50),
            &q.kinds,
            q.year_from,
            q.year_to,
        )
        .await?;
        Ok(recs)
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Doi(d) => get_work(ctx, d).await,
            _ => Ok(None),
        }
    }
}

/// Cross-format journal matching for F15: DOI prefix lookup.
pub async fn journal_by_issn(ctx: &Ctx, issn: &str) -> Result<Option<Value>> {
    let url = format!("{BASE}/journals/{issn}");
    match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
        Ok(v) => Ok(v.get("message").cloned()),
        Err(Error::NotFound) => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_crossref_item() {
        let v: Value = serde_json::from_str(
            r#"{
          "DOI":"10.5555/ABC","title":["Testing Crossref"],
          "author":[{"given":"Siti","family":"Aminah","ORCID":"0000-0002-1825-0097"}],
          "issued":{"date-parts":[[2019,4,1]]},"container-title":["Jurnal Ilmiah"],
          "ISSN":["1234-5678"],"is-referenced-by-count":7,"type":"journal-article",
          "license":[{"URL":"https://creativecommons.org/licenses/by/4.0/"}]
        }"#,
        )
        .unwrap();
        let r = map_item(&v);
        assert_eq!(r.title, "Testing Crossref");
        assert_eq!(r.year, Some(2019));
        assert_eq!(r.authors[0].name, "Siti Aminah");
        assert_eq!(r.license.as_deref(), Some("cc-by-4.0"));
    }
}
