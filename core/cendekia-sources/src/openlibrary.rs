//! Open Library: book search, ISBN lookup, works. No key.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, json_get, json_str, qs, Ctx};
use crate::error::{Error, Result};
use crate::model::{Author, Kind, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, BOOK};
use crate::util::{safe_year, str_at, string_list};

pub const BASE: &str = "https://openlibrary.org";
pub const COVERS: &str = "https://covers.openlibrary.org/b/id";

pub struct OpenLibrary;

fn map_doc(d: &Value) -> Record {
    let title = str_at(d, &["title"]).unwrap_or("Untitled").to_string();
    let mut r = Record::new("openlibrary", Kind::Book, title);
    let key = str_at(d, &["key"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = key.clone();
    if !key.is_empty() {
        r.source_ids.push(("openlibrary".into(), key.clone()));
        r.urls.push(format!("{BASE}{key}"));
    }
    r.year = d
        .get("first_publish_year")
        .and_then(|y| y.as_i64())
        .map(|y| y as i32)
        .or_else(|| safe_year(str_at(d, &["first_publish_date"])));
    r.authors = string_list(d.get("author_name").unwrap_or(&Value::Null))
        .into_iter()
        .map(|n| Author {
            name: n,
            ..Default::default()
        })
        .collect();
    r.isbn = string_list(d.get("isbn").unwrap_or(&Value::Null));
    r.venue = string_list(d.get("publisher").unwrap_or(&Value::Null))
        .into_iter()
        .next();
    if let Some(k) = d.get("key").and_then(|x| x.as_str()) {
        if k.starts_with("/works/") {
            r.urls.insert(0, format!("{BASE}{k}"));
        }
    }
    if let Some(lang) = string_list(d.get("language").unwrap_or(&Value::Null)).first() {
        r.lang = Some(normalize_lang(lang));
    }
    r.subjects = string_list(d.get("subject").unwrap_or(&Value::Null))
        .into_iter()
        .take(8)
        .collect();
    r.oa_status = OaStatus::Unknown;
    if let Some(cover) = d.get("cover_i").and_then(|x| x.as_i64()) {
        r.extra_json = Some(format!(r#"{{"cover":"{COVERS}/{cover}-M.jpg"}}"#));
    }
    r
}

fn normalize_lang(s: &str) -> String {
    match s {
        "eng" | "en" => "en",
        "ind" | "id" => "id",
        other => other,
    }
    .to_string()
}

pub async fn search(ctx: &Ctx, q: &str, page: u32, limit: u32) -> Result<Vec<Record>> {
    if q.trim().is_empty() {
        return Ok(vec![]);
    }
    let url = format!(
        "{BASE}/search.json?{}",
        qs(&[
            ("q", q.to_string()),
            ("page", page.max(1).to_string()),
            ("limit", limit.clamp(1, 50).to_string()),
            ("fields", "key,title,author_name,first_publish_year,publisher,isbn,language,subject,cover_i,first_publish_date".to_string()),
        ])
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("docs").and_then(|x| x.as_array()) {
        for d in arr {
            out.push(map_doc(d));
        }
    }
    Ok(out)
}

pub async fn by_isbn(ctx: &Ctx, isbn: &str) -> Result<Option<Record>> {
    let url = format!("{BASE}/isbn/{isbn}.json");
    match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
        Ok(v) => {
            let mut r = Record::new(
                "openlibrary",
                Kind::Book,
                json_str(&v, &["title"]).unwrap_or("Untitled").to_string(),
            );
            r.isbn.push(isbn.to_string());
            r.source_ids
                .push(("openlibrary".into(), format!("isbn/{isbn}")));
            r.urls.push(format!("{BASE}/isbn/{isbn}"));
            r.year = safe_year(json_str(&v, &["publish_date"]));
            r.venue = json_str(&v, &["publishers", "0"]).map(|s| s.to_string());
            if let Some(arr) = v.get("authors").and_then(|x| x.as_array()) {
                for a in arr {
                    if let Some(key) = json_str(a, &["key"]) {
                        r.authors.push(Author {
                            name: key.replace("/authors/", "OpenLibrary "),
                            ..Default::default()
                        });
                    }
                }
            }
            if let Some(md) = json_str(&v, &["description"]) {
                r.abstract_ = Some(md.to_string());
            }
            if let Some(subj) = v.get("subjects").and_then(|x| x.as_array()) {
                r.subjects = subj
                    .iter()
                    .filter_map(|s| s.as_str().map(|s| s.to_string()))
                    .take(8)
                    .collect();
            }
            Ok(Some(r))
        }
        Err(Error::NotFound) => Ok(None),
        Err(e) => Err(e),
    }
}

#[async_trait]
impl Provider for OpenLibrary {
    fn id(&self) -> &'static str {
        "openlibrary"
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
            Ident::Isbn(i) => by_isbn(ctx, i).await,
            _ => Ok(None),
        }
    }
}

/// Work detail merge used by F35 (ISBN scan) to fill authors when ISBN record lacks them.
pub async fn work_authors(ctx: &Ctx, work_key: &str) -> Result<Vec<String>> {
    let url = format!("{BASE}{work_key}.json");
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    Ok(v.get("authors")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| json_str(x, &["author", "key"]).map(|s| s.replace("/authors/", "")))
                .collect()
        })
        .unwrap_or_default())
}

/// Cover URL helper for UI; None when no cover id present.
pub fn cover_url(record: &Record) -> Option<String> {
    let extra = record.extra_json.as_deref()?;
    let v: Value = serde_json::from_str(extra).ok()?;
    json_get(&v, &["cover"])
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_search_doc() {
        let v: Value = serde_json::from_str(r#"{"docs":[{"key":"/works/OL1W","title":"Buku","author_name":["Penulis"],"first_publish_year":2015,"isbn":["9780306406157"],"language":["ind"]}]}"#).unwrap();
        let r = map_doc(&v["docs"][0].clone());
        assert_eq!(r.year, Some(2015));
        assert_eq!(r.lang.as_deref(), Some("id"));
        assert_eq!(r.authors[0].name, "Penulis");
    }
}
