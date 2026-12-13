//! Semantic Scholar Graph API: search, openAccessPdf, citations with contexts and intents.
//! Optional user key raises the rate limit.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch, json_str, Ctx};
use crate::error::{Error, Result};
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, ARTICLE};

pub const BASE: &str = "https://api.semanticscholar.org/graph/v1";

pub struct SemanticScholar;

fn auth_headers<'a>(ctx: &'a Ctx) -> Vec<(&'static str, &'a str)> {
    match ctx.keys.get("semantic_scholar") {
        Some(k) => vec![("x-api-key", k)],
        None => vec![],
    }
}

fn map_paper(p: &Value) -> Record {
    let title = json_str(p, &["title"]).unwrap_or("Untitled").to_string();
    let mut r = Record::new("semantic_scholar", Kind::Article, title);
    let pid = json_str(p, &["paperId"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = pid.clone();
    if !pid.is_empty() {
        r.source_ids.push(("semantic_scholar".into(), pid.clone()));
        r.urls
            .push(format!("https://www.semanticscholar.org/paper/{pid}"));
    }
    if let Some(doi) = json_str(p, &["externalIds", "DOI"]) {
        r.doi = crate::normalize::norm_doi(doi);
        if let Some(d) = &r.doi {
            r.urls.push(format!("https://doi.org/{d}"));
        }
    }
    r.year = p.get("year").and_then(|y| y.as_i64()).map(|y| y as i32);
    r.citation_count = p.get("citationCount").and_then(|x| x.as_i64());
    r.venue = json_str(p, &["venue"])
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    r.abstract_ = json_str(p, &["abstract"]).map(|s| s.to_string());
    if let Some(auths) = p.get("authors").and_then(|x| x.as_array()) {
        for a in auths {
            if let Some(name) = json_str(a, &["name"]) {
                r.authors.push(Author {
                    name: name.to_string(),
                    ..Default::default()
                });
            }
        }
    }
    if let Some(pdf) = json_str(p, &["openAccessPdf", "url"]) {
        if !pdf.is_empty() {
            r.oa_locations.push(OaLocation {
                url: pdf.to_string(),
                version: Some("published".into()),
                license: None,
                host: Some("semantic_scholar".into()),
                is_pdf: true,
            });
            r.oa_status = OaStatus::Green;
        }
    }
    if let Some(fields) = p.get("s2FieldsOfStudy").and_then(|x| x.as_array()) {
        r.subjects = fields
            .iter()
            .filter_map(|f| {
                f.get("category")
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string())
            })
            .collect();
    }
    r
}

const FIELDS: &str = "paperId,title,abstract,year,venue,citationCount,authors,externalIds,openAccessPdf,s2FieldsOfStudy,publicationTypes";

pub async fn search(
    ctx: &Ctx,
    text: &str,
    limit: u32,
    year: Option<String>,
) -> Result<Vec<Record>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut url = format!(
        "{BASE}/paper/search?query={}&limit={}&fields={FIELDS}",
        percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC),
        limit.clamp(1, 100)
    );
    if let Some(y) = year {
        url.push_str("&year=");
        url.push_str(&y);
    }
    let bytes = fetch(ctx, &url, crate::cache::TTL_METADATA, &auth_headers(ctx)).await?;
    let v: Value = serde_json::from_slice(&bytes)?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("data").and_then(|x| x.as_array()) {
        for p in arr {
            out.push(map_paper(p));
        }
    }
    Ok(out)
}

/// Citations with contexts and intents (F23).
#[derive(Debug, Clone, Default)]
pub struct CitationContext {
    pub citing_title: String,
    pub citing_year: Option<i32>,
    pub contexts: Vec<String>,
    pub intents: Vec<String>,
    pub is_influential: bool,
}

pub async fn citation_contexts(
    ctx: &Ctx,
    paper_id: &str,
    limit: u32,
) -> Result<Vec<CitationContext>> {
    let url = format!(
        "{BASE}/paper/{paper_id}/citations?fields=contexts,intents,isInfluential,title,year&limit={}",
        limit.clamp(1, 100)
    );
    let bytes = fetch(ctx, &url, crate::cache::TTL_CITATIONS, &auth_headers(ctx)).await?;
    let v: Value = serde_json::from_slice(&bytes)?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("data").and_then(|x| x.as_array()) {
        for c in arr {
            let cp = c.get("citingPaper").cloned().unwrap_or_default();
            out.push(CitationContext {
                citing_title: json_str(&cp, &["title"]).unwrap_or("").to_string(),
                citing_year: cp.get("year").and_then(|y| y.as_i64()).map(|y| y as i32),
                contexts: c
                    .get("contexts")
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| s.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
                intents: c
                    .get("intents")
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| s.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default(),
                is_influential: c
                    .get("isInfluential")
                    .and_then(|x| x.as_bool())
                    .unwrap_or(false),
            });
        }
    }
    Ok(out)
}

pub async fn get_paper(ctx: &Ctx, id: &str) -> Result<Option<Record>> {
    let url = format!("{BASE}/paper/{id}?fields={FIELDS}");
    match fetch(ctx, &url, crate::cache::TTL_METADATA, &auth_headers(ctx)).await {
        Ok(b) => {
            let v: Value = serde_json::from_slice(&b)?;
            Ok(Some(map_paper(&v)))
        }
        Err(Error::NotFound) => Ok(None),
        Err(e) => Err(e),
    }
}

#[async_trait]
impl Provider for SemanticScholar {
    fn id(&self) -> &'static str {
        "semantic_scholar"
    }
    fn kinds(&self) -> &'static [Kind] {
        ARTICLE
    }
    fn capabilities(&self) -> Caps {
        &[
            Cap::Search,
            Cap::LookupById,
            Cap::CitationContexts,
            Cap::OaLocations,
        ]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let year = match (q.year_from, q.year_to) {
            (Some(a), Some(b)) => Some(format!("{a}-{b}")),
            (Some(a), None) => Some(format!("{a}-")),
            (None, Some(b)) => Some(format!("-{b}")),
            _ => None,
        };
        search(ctx, &q.full_text(), q.page_size.clamp(1, 50), year).await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Doi(d) => get_paper(ctx, &format!("DOI:{d}")).await,
            Ident::Pmid(p) => get_paper(ctx, &format!("PMID:{p}")).await,
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_s2_paper() {
        let v: Value = serde_json::from_str(
            r#"{
          "paperId":"abc123","title":"Graph API Test","year":2021,"citationCount":3,
          "authors":[{"name":"Andi"}],"externalIds":{"DOI":"10.1/x"},
          "openAccessPdf":{"url":"https://x.org/p.pdf"},"venue":"J"}
        "#,
        )
        .unwrap();
        let r = map_paper(&v);
        assert_eq!(r.title, "Graph API Test");
        assert!(r.has_oa());
        assert_eq!(r.authors[0].name, "Andi");
    }
}
