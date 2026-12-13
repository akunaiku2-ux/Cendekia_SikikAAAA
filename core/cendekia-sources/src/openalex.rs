//! OpenAlex: works, sources, authors, topics, funders, related/referenced/cited-by.
//! CC0 metadata; free API with moderate rate limits (polite pool via `mailto`).

use async_trait::async_trait;

use crate::ctx::{fetch, fetch_json, json_get, json_str, json_str_list, Ctx};
use crate::error::{Error, Result};
use crate::model::{Author, Kind, OaLocation, OaStatus, Provenance, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, ASSORTED};
use crate::util::{abstract_from_inverted_index, safe_year};

pub const BASE: &str = "https://api.openalex.org";

pub struct OpenAlex;

fn mailto_param(ctx: &Ctx) -> String {
    ctx.keys
        .get("email")
        .map(|e| {
            format!(
                "&mailto={}",
                percent_encoding::utf8_percent_encode(e, percent_encoding::NON_ALPHANUMERIC)
            )
        })
        .unwrap_or_default()
}

fn map_work(v: &serde_json::Value) -> Record {
    let mut r = Record::new(
        "openalex",
        Kind::Article,
        json_str(v, &["display_name"])
            .unwrap_or("Untitled")
            .to_string(),
    );
    let id = json_str(v, &["id"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push((
            "openalex".into(),
            id.split('/').next_back().unwrap_or(&id).to_string(),
        ));
    }
    if let Some(doi) = json_str(v, &["doi"]) {
        r.doi = crate::normalize::norm_doi(doi);
    }
    r.year = json_get(v, &["publication_year"])
        .and_then(|x| x.as_i64())
        .map(|y| y as i32)
        .or_else(|| safe_year(json_str(v, &["publication_date"])));
    r.date = json_str(v, &["publication_date"]).map(|s| s.to_string());
    r.citation_count = json_get(v, &["cited_by_count"]).and_then(|x| x.as_i64());
    r.venue = json_str(v, &["primary_location", "source", "display_name"])
        .or_else(|| json_str(v, &["host_venue", "display_name"]))
        .map(|s| s.to_string());
    if let Some(type_) = json_str(v, &["type"]) {
        r.kind = match type_ {
            "book" => Kind::Book,
            "dataset" => Kind::Dataset,
            "dissertation" => Kind::Thesis,
            "preprint" => Kind::Preprint,
            "peer-review" => Kind::Article,
            _ => Kind::Article,
        };
    }
    let oa = json_get(v, &["open_access"]);
    if let Some(oa) = oa {
        r.oa_status = OaStatus::parse(json_str(oa, &["oa_status"]).unwrap_or("unknown"));
        if let Some(url) = json_str(oa, &["oa_url"]) {
            if !url.is_empty() {
                r.oa_locations.push(OaLocation {
                    url: url.to_string(),
                    version: Some("published".into()),
                    license: None,
                    host: Some("openalex".into()),
                    is_pdf: url.to_ascii_lowercase().contains(".pdf") || url.contains("/pdf"),
                });
            }
        }
    }
    if let Some(locs) = json_get(v, &["locations"]).and_then(|x| x.as_array()) {
        for l in locs {
            let url = json_str(l, &["landing_page_url"]).or_else(|| json_str(l, &["pdf_url"]));
            let Some(url) = url else { continue };
            if url.is_empty() {
                continue;
            }
            r.oa_locations.push(OaLocation {
                url: url.to_string(),
                version: json_str(l, &["version"]).map(|s| s.to_string()),
                license: json_str(l, &["license"]).map(|s| s.to_string()),
                host: json_str(l, &["source", "display_name"]).map(|s| s.to_string()),
                is_pdf: json_str(l, &["pdf_url"]).map(|u| u == url).unwrap_or(false),
            });
            if r.oa_locations.len() >= 5 {
                break;
            }
        }
    }
    if let Some(auths) = json_get(v, &["authorships"]).and_then(|x| x.as_array()) {
        for a in auths {
            let name = json_str(a, &["author", "display_name"])
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                continue;
            }
            let mut country = None;
            if let Some(countries) = json_get(a, &["countries"]).and_then(|x| x.as_array()) {
                country = countries
                    .first()
                    .and_then(|c| c.as_str())
                    .map(|s| s.to_string());
            }
            r.authors.push(Author {
                name,
                orcid: json_str(a, &["author", "orcid"]).map(|s| s.to_string()),
                affiliation: json_get(a, &["institutions"])
                    .and_then(|x| x.as_array())
                    .and_then(|a| a.first())
                    .and_then(|i| i.get("display_name"))
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string()),
                country,
                email: json_str(a, &["author", "email"]).map(|s| s.to_string()),
            });
        }
    }
    r.abstract_ =
        json_get(v, &["abstract_inverted_index"]).and_then(|x| abstract_from_inverted_index(x));
    r.is_retracted = json_get(v, &["is_retracted"]).and_then(|x| x.as_bool());
    if r.is_retracted == Some(true) {
        r.retraction_info =
            Some("Ditandai ditarik oleh OpenAlex / flagged retracted by OpenAlex".into());
    }
    r.subjects = json_str_list(v, &["concepts"])
        .into_iter()
        .chain(
            json_get(v, &["topics"])
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|t| {
                            t.get("display_name")
                                .and_then(|s| s.as_str())
                                .map(|s| s.to_string())
                        })
                        .collect::<Vec<String>>()
                })
                .unwrap_or_default(),
        )
        .collect();
    r.lang = json_str(v, &["language"]).map(|s| s.to_string());
    if let Some(primary) = json_str(v, &["primary_location", "landing_page_url"]) {
        r.urls.push(primary.to_string());
    }
    if !id.is_empty() {
        r.urls.push(id.clone());
    }
    if let Some(doi) = &r.doi {
        r.urls.push(format!("https://doi.org/{doi}"));
    }
    r.funders = json_get(v, &["grants"])
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    g.get("funder_display_name")
                        .or_else(|| g.get("funder"))
                        .and_then(|f| {
                            if f.is_string() {
                                f.as_str().map(|s| s.to_string())
                            } else {
                                f.get("display_name")
                                    .and_then(|s| s.as_str())
                                    .map(|s| s.to_string())
                            }
                        })
                })
                .collect()
        })
        .unwrap_or_default();
    r
}

fn filters_for(q: &Query) -> String {
    let mut f = Vec::new();
    if let Some(y) = q.year_from {
        f.push(format!("from_publication_date:{y}-01-01"));
    }
    if let Some(y) = q.year_to {
        f.push(format!("to_publication_date:{y}-12-31"));
    }
    if q.only_oa {
        f.push("is_oa:true".into());
    }
    if let Some(lang) = &q.lang {
        if lang == "id" || lang == "en" {
            f.push(format!("language:{lang}"));
        }
    }
    if !q.kinds.is_empty() && q.kinds.iter().all(|k| *k == Kind::Book) {
        f.push("type:book".into());
    }
    if f.is_empty() {
        String::new()
    } else {
        format!("&filter={}", f.join(","))
    }
}

pub struct WorkRef {
    pub id: String,
    pub title: String,
    pub year: Option<i32>,
    pub cited_by: Option<i64>,
}

pub async fn search_works(
    ctx: &Ctx,
    text: &str,
    page: u32,
    per_page: u32,
    extra: &str,
) -> Result<(Vec<Record>, u64, u64)> {
    if text.trim().is_empty() {
        return Ok((vec![], 0, 0));
    }
    let page = page.max(1);
    let url = format!(
        "{BASE}/works?search={}&per-page={}&page={}{}{}",
        percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC),
        per_page.min(200),
        page,
        extra,
        mailto_param(ctx)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let total = json_get(&v, &["meta", "count"])
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let mut out = Vec::new();
    if let Some(arr) = v.get("results").and_then(|x| x.as_array()) {
        for w in arr {
            out.push(map_work(w));
        }
    }
    Ok((out, total, 0))
}

/// Works that this work references (its bibliography).
pub async fn referenced_works(ctx: &Ctx, work_id: &str, limit: u32) -> Result<Vec<WorkRef>> {
    let openalex_id = work_id.rsplit('/').next().unwrap_or(work_id).to_string();
    let url = format!(
        "{BASE}/works/{}?select=referenced_works{}",
        openalex_id,
        mailto_param(ctx)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut ids: Vec<String> = json_str_list(&v, &["referenced_works"]);
    ids.truncate(limit as usize);
    fetch_works_by_ids(ctx, &ids).await
}

/// Works that cite this work.
pub async fn cited_by(ctx: &Ctx, work_id: &str, limit: u32) -> Result<Vec<WorkRef>> {
    let openalex_id = work_id.rsplit('/').next().unwrap_or(work_id);
    let mut out = Vec::new();
    let per = 100u32.min(limit);
    for page in 1..=((limit as u32).div_ceil(per.max(1)).min(2)) {
        let url = format!(
            "{BASE}/works?filter=cites:{openalex_id}&per-page={per}&page={page}{}",
            mailto_param(ctx)
        );
        let v = fetch_json(ctx, &url, crate::cache::TTL_CITATIONS).await?;
        let Some(arr) = v.get("results").and_then(|x| x.as_array()) else {
            break;
        };
        for w in arr {
            out.push(WorkRef {
                id: json_str(w, &["id"]).unwrap_or_default().to_string(),
                title: json_str(w, &["display_name"])
                    .unwrap_or("Untitled")
                    .to_string(),
                year: json_get(w, &["publication_year"])
                    .and_then(|x| x.as_i64())
                    .map(|y| y as i32),
                cited_by: json_get(w, &["cited_by_count"]).and_then(|x| x.as_i64()),
            });
        }
        if arr.len() < per as usize {
            break;
        }
    }
    out.truncate(limit as usize);
    Ok(out)
}

/// Batch fetch works by OpenAlex ids (chunked 50 per request).
pub async fn fetch_works_by_ids(ctx: &Ctx, ids: &[String]) -> Result<Vec<WorkRef>> {
    let mut out = Vec::new();
    for chunk in ids.chunks(50) {
        let join = chunk
            .iter()
            .map(|i| i.rsplit('/').next().unwrap_or(i))
            .collect::<Vec<_>>()
            .join(",");
        let url = format!(
            "{BASE}/works?filter=openalex_id:{join}&per-page=50&select=id,display_name,publication_year,cited_by_count{}",
            mailto_param(ctx)
        );
        let v = match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
            Ok(v) => v,
            Err(_) => continue,
        };
        if let Some(arr) = v.get("results").and_then(|x| x.as_array()) {
            for w in arr {
                out.push(WorkRef {
                    id: json_str(w, &["id"]).unwrap_or_default().to_string(),
                    title: json_str(w, &["display_name"])
                        .unwrap_or("Untitled")
                        .to_string(),
                    year: json_get(w, &["publication_year"])
                        .and_then(|x| x.as_i64())
                        .map(|y| y as i32),
                    cited_by: json_get(w, &["cited_by_count"]).and_then(|x| x.as_i64()),
                });
            }
        }
    }
    Ok(out)
}

/// Group-by counts used by F28 (research gaps) and F19.
pub async fn group_by(
    ctx: &Ctx,
    text: &str,
    field: &str,
    extra_filter: &str,
) -> Result<Vec<(String, u64)>> {
    let url = format!(
        "{BASE}/works?search={}&group_by={field}&per-page=1{extra_filter}{}",
        percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC),
        mailto_param(ctx)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("group_by").and_then(|x| x.as_array()) {
        for g in arr {
            let key = json_str(g, &["key_display_name"]).unwrap_or("").to_string();
            let count = json_get(g, &["count"])
                .and_then(|x| x.as_u64())
                .unwrap_or(0);
            if !key.is_empty() {
                out.push((key, count));
            }
        }
    }
    Ok(out)
}

/// Autocomplete authors for F32 with activity and topics.
#[derive(Debug, Clone, Default)]
pub struct AuthorHit {
    pub id: String,
    pub name: String,
    pub orcid: Option<String>,
    pub institution: Option<String>,
    pub country: Option<String>,
    pub works_count: Option<i64>,
    pub last_known_year: Option<i32>,
    pub topics: Vec<String>,
}

pub async fn search_authors(ctx: &Ctx, text: &str, limit: u32) -> Result<Vec<AuthorHit>> {
    let url = format!(
        "{BASE}/authors?search={}&per-page={}{}",
        percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC),
        limit.min(50),
        mailto_param(ctx)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("results").and_then(|x| x.as_array()) {
        for a in arr {
            out.push(AuthorHit {
                id: json_str(a, &["id"]).unwrap_or_default().to_string(),
                name: json_str(a, &["display_name"])
                    .unwrap_or_default()
                    .to_string(),
                orcid: json_str(a, &["orcid"]).map(|s| s.to_string()),
                institution: json_str(a, &["last_known_institutions", "0", "display_name"])
                    .or_else(|| {
                        json_get(a, &["last_known_institutions"])
                            .and_then(|x| x.as_array())
                            .and_then(|x| x.first())
                            .and_then(|i| i.get("display_name"))
                            .and_then(|s| s.as_str())
                    })
                    .map(|s| s.to_string()),
                country: json_get(a, &["last_known_institutions"])
                    .and_then(|x| x.as_array())
                    .and_then(|x| x.first())
                    .and_then(|i| i.get("country_code"))
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string()),
                works_count: json_get(a, &["works_count"]).and_then(|x| x.as_i64()),
                last_known_year: json_get(a, &["counts_by_year"])
                    .and_then(|x| x.as_array())
                    .and_then(|x| x.first())
                    .and_then(|y| y.get("year"))
                    .and_then(|y| y.as_i64())
                    .map(|y| y as i32),
                topics: json_get(a, &["topics"])
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|t| {
                                t.get("display_name")
                                    .and_then(|s| s.as_str())
                                    .map(|s| s.to_string())
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            });
        }
    }
    Ok(out)
}

/// Related works (same topic) filtered to open access, for F10 (c) alternatives.
pub async fn related_open(ctx: &Ctx, work_id: &str, limit: u32) -> Result<Vec<Record>> {
    let openalex_id = work_id.rsplit('/').next().unwrap_or(work_id);
    let url = format!(
        "{BASE}/works?filter=related_to:{openalex_id},is_oa:true&per-page={}&sort=cited_by_count:desc{}",
        limit.min(25),
        mailto_param(ctx)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("results").and_then(|x| x.as_array()) {
        for w in arr {
            out.push(map_work(w));
        }
    }
    Ok(out)
}

/// Full work detail used by many features.
pub async fn get_work(ctx: &Ctx, openalex_id: &str) -> Result<Option<Record>> {
    let id = openalex_id.rsplit('/').next().unwrap_or(openalex_id);
    let url = format!("{BASE}/works/{id}{}", mailto_param(ctx).replace('&', "?"));
    match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
        Ok(v) => Ok(Some(map_work(&v))),
        Err(Error::NotFound) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Sources (journals) search, used by F05/F15.
pub async fn search_sources(ctx: &Ctx, text: &str, limit: u32) -> Result<Vec<serde_json::Value>> {
    let url = format!(
        "{BASE}/sources?search={}&per-page={}{}",
        percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC),
        limit.min(25),
        mailto_param(ctx)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    Ok(v.get("results")
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default())
}

#[async_trait]
impl Provider for OpenAlex {
    fn id(&self) -> &'static str {
        "openalex"
    }
    fn kinds(&self) -> &'static [Kind] {
        ASSORTED
    }
    fn capabilities(&self) -> Caps {
        &[
            Cap::Search,
            Cap::LookupById,
            Cap::Citations,
            Cap::OaLocations,
            Cap::GroupBy,
            Cap::Funders,
        ]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let extra = filters_for(q);
        let (recs, _, _) = search_works(
            ctx,
            &q.full_text(),
            q.page,
            q.page_size.clamp(1, 50),
            &extra,
        )
        .await?;
        Ok(recs)
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::OpenAlex(x) => get_work(ctx, x).await,
            Ident::Doi(doi) => {
                let url = format!(
                    "{BASE}/works/doi:{doi}{}",
                    mailto_param(ctx).replace('&', "?")
                );
                match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
                    Ok(v) => Ok(Some(map_work(&v))),
                    Err(Error::NotFound) => Ok(None),
                    Err(e) => Err(e),
                }
            }
            Ident::Pmid(pmid) => {
                let url = format!(
                    "{BASE}/works/pmid:{pmid}{}",
                    mailto_param(ctx).replace('&', "?")
                );
                match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
                    Ok(v) => Ok(Some(map_work(&v))),
                    Err(Error::NotFound) => Ok(None),
                    Err(e) => Err(e),
                }
            }
            _ => Ok(None),
        }
    }
}

/// Plain-text fetch used by the harvest tool for public pages (robots-aware callers).
pub async fn raw_get(ctx: &Ctx, url: &str) -> Result<Vec<u8>> {
    fetch(ctx, url, 3600, &[]).await
}

pub fn provenance_of(r: &Record) -> Option<Provenance> {
    r.provenance.first().cloned()
}

/// Re-export used by callers needing the reconstruction helper without the util module name.
pub fn abstract_of(v: &serde_json::Value) -> Option<String> {
    json_get(v, &["abstract_inverted_index"]).and_then(abstract_from_inverted_index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_work_json() {
        let v: serde_json::Value = serde_json::from_str(r#"{
            "id":"https://openalex.org/W123","doi":"https://doi.org/10.1/ABC",
            "display_name":"A Study","publication_year":2020,"cited_by_count":12,
            "type":"article","language":"en","is_retracted":false,
            "open_access":{"oa_status":"gold","oa_url":"https://x.org/a.pdf"},
            "authorships":[{"author":{"display_name":"Budi Santoso","orcid":null},"countries":["ID"],"institutions":[{"display_name":"Universitas Syiah Kuala"}]}],
            "abstract_inverted_index":{"hello":[0],"world":[1]}
        }"#).unwrap();
        let r = map_work(&v);
        assert_eq!(r.title, "A Study");
        assert_eq!(r.doi.as_deref(), Some("10.1/abc"));
        assert_eq!(r.authors[0].country.as_deref(), Some("ID"));
        assert_eq!(r.abstract_.as_deref(), Some("hello world"));
        assert_eq!(r.oa_status, OaStatus::Gold);
    }
}
