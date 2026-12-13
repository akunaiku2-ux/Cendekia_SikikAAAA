//! Internet Archive advancedsearch: only items marked borrowable or public downloadable.
//! We never present restricted items as free downloads.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch, fetch_json, json_str, qs, Ctx};
use crate::error::Result;
use crate::model::{Author, Kind, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, BOOK};
use crate::util::{safe_year, str_at, string_list};

pub const BASE: &str = "https://archive.org";
pub const SEARCH: &str = "https://archive.org/advancedsearch.php";

pub struct InternetArchive;

fn map_doc(d: &Value) -> Record {
    let title = str_at(d, &["title"]).unwrap_or("Untitled").to_string();
    let mut r = Record::new("internet_archive", Kind::Book, title);
    let id = str_at(d, &["identifier"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("internet_archive".into(), id.clone()));
        r.urls.push(format!("{BASE}/details/{id}"));
    }
    r.year = d
        .get("year")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse().ok())
        .or_else(|| {
            d.get("publicdate")
                .and_then(|v| v.as_str())
                .and_then(|s| safe_year(Some(s)))
        });
    r.authors = string_list(d.get("creator").unwrap_or(&Value::Null))
        .into_iter()
        .map(|n| Author {
            name: n,
            ..Default::default()
        })
        .collect();
    r.venue = Some("Internet Archive".into());
    let access = if json_str(d, &["access-restricted-item"]) == Some("true") {
        "pinjam digital"
    } else {
        "unduh publik"
    };
    r.abstract_ = Some(format!("Akses: {access}"));
    r.lang = string_list(d.get("language").unwrap_or(&Value::Null))
        .first()
        .map(|l| {
            match l.as_str() {
                "Ind" | "ind" | "Indonesian" => "id",
                "English" | "eng" | "en" => "en",
                _ => "other",
            }
            .to_string()
        });
    r.subjects = string_list(d.get("subject").unwrap_or(&Value::Null))
        .into_iter()
        .take(8)
        .collect();
    r.oa_status = if access == "unduh publik" {
        OaStatus::Gold
    } else {
        OaStatus::Closed
    };
    r
}

pub async fn search(ctx: &Ctx, text: &str, page: u32, limit: u32) -> Result<Vec<Record>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let q = format!("(mediatype:texts) AND ({text}) AND (collection:(americana OR books OR opensource OR digital-library OR inlibrary))");
    let mut pairs = vec![
        ("q", q),
        (
            "fl[]",
            "identifier,title,creator,year,language,subject,publicdate,access-restricted-item"
                .to_string(),
        ),
        (
            "fl[]",
            "identifier,title,creator,year,language,subject,publicdate".to_string(),
        ),
        ("rows", limit.clamp(1, 50).to_string()),
        ("page", page.max(1).to_string()),
        ("output", "json".to_string()),
    ];
    pairs.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    let url = format!(
        "{SEARCH}?{}",
        qs(&pairs
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect::<Vec<_>>())
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("response")
        .and_then(|r| r.get("docs"))
        .and_then(|x| x.as_array())
    {
        for d in arr {
            out.push(map_doc(d));
        }
    }
    Ok(out)
}

/// Downloadable text/PDF URL for a borrowable item, or the details page otherwise.
pub async fn access_for(ctx: &Ctx, identifier: &str) -> Result<(String, bool)> {
    let url = format!("{BASE}/metadata/{identifier}");
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let restricted = str_at(&v, &["metadata", "access-restricted-item"]) == Some("true");
    if restricted {
        return Ok((format!("{BASE}/details/{identifier}"), false));
    }
    if let Some(name) = v.get("files").and_then(|f| f.as_array()).and_then(|a| {
        a.iter()
            .find(|f| {
                json_str(f, &["format"])
                    .map(|x| x.contains("PDF"))
                    .unwrap_or(false)
            })
            .and_then(|f| json_str(f, &["name"]))
    }) {
        return Ok((format!("{BASE}/download/{identifier}/{name}"), true));
    }
    Ok((format!("{BASE}/details/{identifier}"), false))
}

/// Fetch raw bytes for a downloadable item (used by the download queue).
pub async fn download_bytes(ctx: &Ctx, url: &str) -> Result<Vec<u8>> {
    fetch(ctx, url, 0, &[]).await
}

#[async_trait]
impl Provider for InternetArchive {
    fn id(&self) -> &'static str {
        "internet_archive"
    }
    fn kinds(&self) -> &'static [Kind] {
        BOOK
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::LookupById]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(ctx, &q.full_text(), q.page, q.page_size.clamp(1, 50)).await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Url(u) if u.contains("archive.org") => {
                let ident = u.rsplit('/').next().unwrap_or("").to_string();
                if ident.is_empty() {
                    return Ok(None);
                }
                let mut r = Record::new("internet_archive", Kind::Book, ident.clone());
                r.source_ids
                    .push(("internet_archive".into(), ident.clone()));
                let (url, free) = access_for(ctx, &ident).await?;
                r.urls.push(url);
                r.oa_status = if free {
                    OaStatus::Gold
                } else {
                    OaStatus::Closed
                };
                Ok(Some(r))
            }
            _ => Ok(None),
        }
    }
}
