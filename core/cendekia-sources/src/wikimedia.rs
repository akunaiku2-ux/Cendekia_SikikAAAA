//! Wikipedia/Wikidata: F30 entry points (references inside Wikipedia articles) and
//! F33 two-language glossary via Wikidata labels. MediaWiki Action API + WDQS-free
//! `wbsearchentities` (no SPARQL endpoint dependency, keeps rate limits gentle).

use crate::util::str_at;
use async_trait::async_trait;

use crate::ctx::{fetch_json, json_str, qs, Ctx};
use crate::error::Result;
use crate::model::{Kind, OaStatus, Record};
use crate::provider::{Cap, Caps, Provider, Query, ASSORTED};

pub const ID_WIKI: &str = "https://id.wikipedia.org/w/api.php";
pub const EN_WIKI: &str = "https://en.wikipedia.org/w/api.php";
pub const WIKIDATA_API: &str = "https://www.wikidata.org/w/api.php";

pub struct Wikipedia;
pub struct Wikidata;

/// A reference (DOI/ISBN/URL) found in a Wikipedia article (F30).
#[derive(Debug, Clone)]
pub struct WikiReference {
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub url: Option<String>,
    pub title: Option<String>,
    pub article: String,
    pub lang: String,
}

/// Fetch wikitext of an article and extract identifiers from citation templates.
pub async fn article_references(ctx: &Ctx, lang: &str, title: &str) -> Result<Vec<WikiReference>> {
    let api = if lang == "id" { ID_WIKI } else { EN_WIKI };
    let url = format!(
        "{api}?{}",
        qs(&[
            ("action", "parse".to_string()),
            ("page", title.to_string()),
            ("prop", "wikitext".to_string()),
            ("format", "json".to_string()),
            ("formatversion", "2".to_string()),
        ])
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let wikitext = str_at(&v, &["parse", "wikitext"]).unwrap_or("");
    Ok(extract_citations(wikitext, title, lang))
}

pub fn extract_citations(wikitext: &str, article: &str, lang: &str) -> Vec<WikiReference> {
    let mut out = Vec::new();
    for chunk in wikitext.split("{{cite").skip(1) {
        let body = chunk.split("}}").next().unwrap_or("");
        let mut refr = WikiReference {
            doi: None,
            isbn: None,
            url: None,
            title: None,
            article: article.to_string(),
            lang: lang.to_string(),
        };
        for part in body.split('|') {
            if let Some((k, val)) = part.split_once('=') {
                let key = k.trim().to_ascii_lowercase();
                let val = val.trim().trim_matches(|c| c == '}' || c == ']');
                match key.as_str() {
                    "doi" => refr.doi = crate::normalize::norm_doi(val),
                    "isbn" => refr.isbn = crate::normalize::norm_isbn(val),
                    "url" => {
                        if val.starts_with("http") {
                            refr.url = Some(val.to_string())
                        }
                    }
                    "title" => refr.title = Some(val.to_string()),
                    _ => {}
                }
            }
        }
        if refr.doi.is_some() || refr.isbn.is_some() || refr.url.is_some() {
            out.push(refr);
        }
        if out.len() >= 40 {
            break;
        }
    }
    out
}

/// Build a Wikipedia article URL with proper percent-encoding for special characters.
pub fn article_url(lang: &str, title: &str) -> String {
    const WIKI_PATH: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'_')
        .remove(b'-')
        .remove(b'.')
        .remove(b':')
        .remove(b'(')
        .remove(b')')
        .remove(b'/');
    let slug = title.replace(' ', "_");
    let encoded = percent_encoding::utf8_percent_encode(&slug, WIKI_PATH);
    format!("https://{lang}.wikipedia.org/wiki/{encoded}")
}

/// Search Wikipedia (both languages) and return article hits as Records.
pub async fn search_articles(ctx: &Ctx, text: &str, lang: &str) -> Result<Vec<Record>> {
    let api = if lang == "id" { ID_WIKI } else { EN_WIKI };
    let url = format!(
        "{api}?{}",
        qs(&[
            ("action", "query".to_string()),
            ("list", "search".to_string()),
            ("srsearch", text.to_string()),
            ("srlimit", "8".to_string()),
            ("format", "json".to_string()),
        ])
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("query")
        .and_then(|q| q.get("search"))
        .and_then(|x| x.as_array())
    {
        for s in arr {
            let title = json_str(s, &["title"]).unwrap_or("").to_string();
            if title.is_empty() {
                continue;
            }
            let mut r = Record::new("wikipedia", Kind::Other, title.clone());
            r.source_ids
                .push(("wikipedia".into(), format!("{lang}:{title}")));
            r.urls.push(article_url(lang, &title));
            r.abstract_ = json_str(s, &["snippet"]).map(crate::rss::strip_html);
            r.lang = Some(lang.to_string());
            r.oa_status = OaStatus::Diamond;
            r.venue = Some("Wikipedia (pintu masuk, bukan sumber kutipan)".into());
            out.push(r);
        }
    }
    Ok(out)
}

/// Wikidata entity search (labels) for the glossary (F33).
pub async fn search_entities(
    ctx: &Ctx,
    text: &str,
    lang: &str,
) -> Result<Vec<(String, String, String)>> {
    let url = format!(
        "{WIKIDATA_API}?{}",
        qs(&[
            ("action", "wbsearchentities".to_string()),
            ("search", text.to_string()),
            ("language", lang.to_string()),
            ("uselang", lang.to_string()),
            ("limit", "10".to_string()),
            ("format", "json".to_string()),
        ])
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get("search").and_then(|x| x.as_array()) {
        for e in arr {
            let id = json_str(e, &["id"]).unwrap_or("").to_string();
            let label = json_str(e, &["label"]).unwrap_or("").to_string();
            let desc = json_str(e, &["description"]).unwrap_or("").to_string();
            if !id.is_empty() && !label.is_empty() {
                out.push((id, label, desc));
            }
        }
    }
    Ok(out)
}

/// Fetch labels/aliases in both languages for a QID (glossary builder).
pub async fn entity_labels(ctx: &Ctx, qid: &str) -> Result<Vec<(String, String)>> {
    let url = format!(
        "{WIKIDATA_API}?{}",
        qs(&[
            ("action", "wbgetentities".to_string()),
            ("ids", qid.to_string()),
            ("props", "labels|aliases".to_string()),
            ("languages", "id|en".to_string()),
            ("format", "json".to_string()),
        ])
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(labels) = v
        .get("entities")
        .and_then(|e| e.get(qid))
        .and_then(|e| e.get("labels"))
    {
        for lang in ["id", "en"] {
            if let Some(v) = labels
                .get(lang)
                .and_then(|l| l.get("value"))
                .and_then(|s| s.as_str())
            {
                out.push((lang.to_string(), v.to_string()));
            }
        }
    }
    Ok(out)
}

#[async_trait]
impl Provider for Wikipedia {
    fn id(&self) -> &'static str {
        "wikipedia"
    }
    fn kinds(&self) -> &'static [Kind] {
        ASSORTED
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let text = q.full_text();
        let mut out = search_articles(ctx, &text, "id").await.unwrap_or_default();
        out.extend(search_articles(ctx, &text, "en").await.unwrap_or_default());
        Ok(out)
    }
}

#[async_trait]
impl Provider for Wikidata {
    fn id(&self) -> &'static str {
        "wikidata"
    }
    fn kinds(&self) -> &'static [Kind] {
        ASSORTED
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let entities = search_entities(ctx, &q.full_text(), "id").await?;
        Ok(entities
            .into_iter()
            .map(|(id, label, desc)| {
                let mut r = Record::new("wikidata", Kind::Other, label);
                r.source_ids.push(("wikidata".into(), id.clone()));
                r.urls.push(format!("https://www.wikidata.org/wiki/{id}"));
                r.abstract_ = Some(desc);
                r.oa_status = OaStatus::Diamond;
                r
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_cite_templates() {
        let wt = "Text {{cite journal|title=Kemiskinan|doi=10.1000/ABC|url=https://x.org}} and {{cite book|title=B|isbn=0-306-40615-2}}";
        let refs = extract_citations(wt, "Kemiskinan", "id");
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].doi.as_deref(), Some("10.1000/abc"));
        assert_eq!(refs[1].isbn.as_deref(), Some("9780306406157"));
    }

    #[test]
    fn article_url_encodes_reserved_characters() {
        let u1 = article_url("en", "C# (programming language)");
        assert_eq!(
            u1,
            "https://en.wikipedia.org/wiki/C%23_(programming_language)"
        );
        let u2 = article_url("id", "Tanya & Jawab?");
        assert_eq!(u2, "https://id.wikipedia.org/wiki/Tanya_%26_Jawab%3F");
    }
}
