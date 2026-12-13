//! arXiv Atom API: search and metadata. No key; be polite (one request per 3 s).

use async_trait::async_trait;

use crate::ctx::{fetch, Ctx};
use crate::error::{Error, Result};
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query};
use crate::util::safe_year;

pub const BASE: &str = "https://export.arxiv.org/api/query";

pub struct Arxiv;

fn parse_atom(xml: &str) -> Result<Vec<Record>> {
    let feed = crate::rss::parse_feed(xml.as_bytes())?;
    let mut out = Vec::new();
    for it in feed.items {
        let mut r = Record::new("arxiv", Kind::Article, it.title.clone());
        let id_url = if it.guid.is_empty() {
            it.link.clone()
        } else {
            it.guid.clone()
        };
        let arxiv_id = id_url.split("/abs/").last().unwrap_or(&id_url).to_string();
        r.provenance[0].external_id = arxiv_id.clone();
        r.source_ids.push(("arxiv".into(), arxiv_id.clone()));
        r.urls.push(id_url.clone());
        if !it.link.is_empty() && it.link != id_url {
            r.urls.push(it.link.clone());
        }
        if !arxiv_id.is_empty() {
            r.oa_locations.push(OaLocation {
                url: format!("https://arxiv.org/pdf/{arxiv_id}"),
                version: Some("submitted".into()),
                license: None,
                host: Some("arxiv".into()),
                is_pdf: true,
            });
            r.oa_status = OaStatus::Green;
        }
        r.kind = Kind::Preprint;
        r.abstract_ = Some(it.summary.clone());
        r.year = safe_year(it.pub_date.as_deref());
        r.date = it.pub_date.clone();
        r.lang = Some("en".into());
        r.subjects = it.categories.clone();
        // Authors are embedded in the Atom `<author><name>` nodes; reuse the raw XML pass.
        r.authors = extract_authors(xml, &it.title);
        out.push(r);
    }
    Ok(out)
}

fn extract_authors(xml: &str, _title: &str) -> Vec<Author> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut author_depth: Option<usize> = None;
    let mut name_depth: Option<usize> = None;
    let mut buf = String::new();
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf_ev = Vec::new();
    loop {
        match reader.read_event_into(&mut buf_ev) {
            Ok(quick_xml::events::Event::Start(e)) => {
                depth += 1;
                let local = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if local.ends_with("author") && author_depth.is_none() {
                    author_depth = Some(depth);
                } else if local.ends_with("name") && author_depth.is_some() && name_depth.is_none()
                {
                    name_depth = Some(depth);
                    buf.clear();
                }
            }
            Ok(quick_xml::events::Event::Text(t)) => {
                if name_depth.is_some() {
                    buf.push_str(&t.unescape().unwrap_or_default());
                }
            }
            Ok(quick_xml::events::Event::End(e)) => {
                let local = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if Some(depth) == name_depth && local.ends_with("name") {
                    let name = buf.trim().to_string();
                    if !name.is_empty() {
                        out.push(Author {
                            name,
                            ..Default::default()
                        });
                    }
                    name_depth = None;
                }
                if Some(depth) == author_depth && local.ends_with("author") {
                    author_depth = None;
                }
                depth = depth.saturating_sub(1);
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        buf_ev.clear();
    }
    out
}

pub async fn search(ctx: &Ctx, q: &str, max: u32) -> Result<Vec<Record>> {
    if q.trim().is_empty() {
        return Ok(vec![]);
    }
    let query = format!("all:{}", q.trim().replace('"', ""));
    let url = format!(
        "{BASE}?search_query={}&start=0&max_results={}",
        percent_encoding::utf8_percent_encode(&query, percent_encoding::NON_ALPHANUMERIC),
        max.clamp(1, 50)
    );
    let bytes = fetch(ctx, &url, crate::cache::TTL_METADATA, &[]).await?;
    let xml = String::from_utf8_lossy(&bytes);
    if !xml.contains("<feed") {
        return Err(Error::Parse("arxiv: unexpected payload".into()));
    }
    parse_atom(&xml)
}

pub async fn by_id(ctx: &Ctx, id: &str) -> Result<Option<Record>> {
    let url = format!(
        "{BASE}?id_list={}",
        percent_encoding::utf8_percent_encode(id, percent_encoding::NON_ALPHANUMERIC)
    );
    let bytes = fetch(ctx, &url, crate::cache::TTL_METADATA, &[]).await?;
    let xml = String::from_utf8_lossy(&bytes);
    let mut recs = parse_atom(&xml)?;
    Ok(recs.pop())
}

#[async_trait]
impl Provider for Arxiv {
    fn id(&self) -> &'static str {
        "arxiv"
    }
    fn kinds(&self) -> &'static [Kind] {
        &[Kind::Preprint, Kind::Article]
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::LookupById, Cap::OaLocations]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(ctx, &q.full_text(), q.page_size.clamp(1, 50)).await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        match id {
            Ident::Arxiv(a) => by_id(ctx, a).await,
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title type="html">ArXiv Query</title>
  <entry>
    <id>http://arxiv.org/abs/2301.00001v1</id>
    <updated>2023-01-01T00:00:00Z</updated>
    <published>2023-01-01T00:00:00Z</published>
    <title>Learning Rust for Android</title>
    <summary>We study Rust on Android.</summary>
    <author><name>Ada Lovelace</name></author>
    <author><name>Budi Santoso</name></author>
    <link href="http://arxiv.org/abs/2301.00001v1" rel="alternate" type="text/html"/>
  </entry>
</feed>"#;

    #[test]
    fn parses_atom_feed() {
        let recs = parse_atom(SAMPLE).unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].title, "Learning Rust for Android");
        assert!(recs[0].oa_locations[0].url.contains("2301.00001v1"));
        assert_eq!(recs[0].year, Some(2023));
    }
}
