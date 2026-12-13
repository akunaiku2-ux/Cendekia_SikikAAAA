//! Google Books API: ISBN metadata fallback (F35). Works keyless at low volume;
//! an optional user key raises quota.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch_json, qs, Ctx};
use crate::error::Result;
use crate::model::{Author, Kind, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, BOOK};
use crate::util::{safe_year, str_at, string_list};

pub const BASE: &str = "https://www.googleapis.com/books/v1";

pub struct GoogleBooks;

fn map_vol(v: &Value) -> Record {
    let info = v.get("volumeInfo").cloned().unwrap_or_default();
    let title = str_at(&info, &["title"]).unwrap_or("Untitled").to_string();
    let mut r = Record::new("google_books", Kind::Book, title);
    let id = str_at(v, &["id"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("google_books".into(), id));
        r.urls.push(format!(
            "https://books.google.com/books?id={}",
            str_at(v, &["id"]).unwrap_or("")
        ));
    }
    r.authors = string_list(info.get("authors").unwrap_or(&Value::Null))
        .into_iter()
        .map(|n| Author {
            name: n,
            ..Default::default()
        })
        .collect();
    r.year = safe_year(str_at(&info, &["publishedDate"]));
    r.abstract_ = str_at(&info, &["description"]).map(|s| s.to_string());
    r.venue = str_at(&info, &["publisher"]).map(|s| s.to_string());
    r.lang = str_at(&info, &["language"]).map(|s| s.to_string());
    r.subjects = string_list(info.get("categories").unwrap_or(&Value::Null));
    if let Some(ids) = info.get("industryIdentifiers").and_then(|x| x.as_array()) {
        for i in ids {
            if let Some(v) = str_at(i, &["identifier"]) {
                if let Some(isbn) = crate::normalize::norm_isbn(v) {
                    r.isbn.push(isbn);
                }
            }
        }
    }
    r.oa_status = OaStatus::Unknown;
    r
}

pub async fn by_isbn(ctx: &Ctx, isbn: &str) -> Result<Option<Record>> {
    let mut pairs = vec![("q", format!("isbn:{isbn}"))];
    if let Some(k) = ctx.keys.get("google_books") {
        pairs.push(("key", k.to_string()));
    }
    let url = format!(
        "{BASE}/volumes?{}",
        qs(&pairs
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect::<Vec<_>>())
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    Ok(v.get("items")
        .and_then(|x| x.as_array())
        .and_then(|a| a.first())
        .map(map_vol))
}

pub async fn search(ctx: &Ctx, text: &str) -> Result<Vec<Record>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut pairs = vec![("q", text.to_string()), ("maxResults", "20".to_string())];
    if let Some(k) = ctx.keys.get("google_books") {
        pairs.push(("key", k.to_string()));
    }
    let url = format!(
        "{BASE}/volumes?{}",
        qs(&pairs
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect::<Vec<_>>())
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    Ok(v.get("items")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().map(map_vol).collect())
        .unwrap_or_default())
}

#[async_trait]
impl Provider for GoogleBooks {
    fn id(&self) -> &'static str {
        "google_books"
    }
    fn kinds(&self) -> &'static [Kind] {
        BOOK
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::LookupById]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(ctx, &q.full_text()).await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Isbn(i) => by_isbn(ctx, i).await,
            _ => Ok(None),
        }
    }
}
