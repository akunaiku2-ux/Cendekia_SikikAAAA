//! Tolerant RSS 2.0 / Atom feed parser (F44 opportunities) and a tiny RSS reader.

use crate::error::{Error, Result};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeedItem {
    pub title: String,
    pub link: String,
    pub summary: String,
    pub pub_date: Option<String>,
    pub deadline: Option<String>,
    pub guid: String,
    pub categories: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Feed {
    pub title: String,
    pub items: Vec<FeedItem>,
}

fn text_of(e: &quick_xml::events::BytesText) -> String {
    e.unescape().unwrap_or_default().to_string()
}

/// Parse either an RSS `<item>` list or an Atom `<entry>` list. Never fails on the
/// absence of optional elements; only errors on malformed XML.
pub fn parse_feed(xml: &[u8]) -> Result<Feed> {
    let mut reader = quick_xml::Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut feed = Feed::default();
    let mut cur: Option<FeedItem> = None;
    let mut field: Vec<u8> = Vec::new();
    let mut scope: Vec<Vec<u8>> = Vec::new();
    let mut buf = Vec::new();
    let mut in_item = false;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(e)) => {
                let name = e.name().as_ref().to_vec();
                let local = local_name(&name);
                scope.push(name.clone());
                match local.as_str() {
                    "item" | "entry" => {
                        in_item = true;
                        cur = Some(FeedItem::default());
                    }
                    _ => field = name,
                }
            }
            Ok(quick_xml::events::Event::End(e)) => {
                let name = e.name().as_ref().to_vec();
                if in_item && matches!(local_name(&name).as_str(), "item" | "entry") {
                    if let Some(item) = cur.take() {
                        feed.items.push(item);
                    }
                    in_item = false;
                }
                if scope.last() == Some(&name) {
                    scope.pop();
                }
                field.clear();
            }
            Ok(quick_xml::events::Event::Text(t)) => {
                let txt = text_of(&t);
                apply_text(&txt, in_item, &field, &mut feed, cur.as_mut());
            }
            Ok(quick_xml::events::Event::CData(c)) => {
                let txt = String::from_utf8_lossy(c.as_ref()).into_owned();
                apply_text(&txt, in_item, &field, &mut feed, cur.as_mut());
            }
            Ok(quick_xml::events::Event::Empty(e)) => {
                let name = e.name().as_ref().to_vec();
                if matches!(
                    local_name(&name).as_str(),
                    "category" | "dc:subject" | "subject"
                ) {
                    if let Some(item) = cur.as_mut() {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"term" || attr.key.as_ref() == b"label" {
                                if let Ok(v) = attr.unescape_value() {
                                    item.categories.push(v.to_string());
                                }
                            }
                        }
                    }
                }
                if local_name(&name) == "link" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"href" {
                            if let (Ok(v), Some(item)) = (attr.unescape_value(), cur.as_mut()) {
                                if item.link.is_empty() {
                                    item.link = v.to_string();
                                }
                            }
                        }
                    }
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(Error::Parse(format!("rss: {e}"))),
        }
        buf.clear();
    }
    if feed.items.is_empty() && feed.title.is_empty() {
        return Err(Error::Parse("rss: no items".into()));
    }
    Ok(feed)
}

fn apply_text(
    txt: &str,
    in_item: bool,
    field: &[u8],
    feed: &mut Feed,
    cur: Option<&mut FeedItem>,
) {
    let trimmed = txt.trim();
    if trimmed.is_empty() {
        return;
    }
    if !in_item {
        if local_name(field) == "title" {
            if !feed.title.is_empty() {
                feed.title.push(' ');
            }
            feed.title.push_str(trimmed);
        }
    } else if let Some(item) = cur {
        match local_name(field).as_str() {
            "title" => item.title = trimmed.to_string(),
            "link" => {
                if item.link.is_empty() {
                    item.link = trimmed.to_string();
                }
            }
            "description" | "summary" | "content" => {
                if item.summary.is_empty() {
                    item.summary = strip_html(txt).trim().to_string();
                }
            }
            "pubdate" | "published" | "updated" | "date" => {
                item.pub_date = Some(trimmed.to_string())
            }
            "deadline" | "closes" | "applicationdeadline" => {
                item.deadline = Some(trimmed.to_string())
            }
            "guid" | "id" => item.guid = trimmed.to_string(),
            "category" => item.categories.push(trimmed.to_string()),
            _ => {}
        }
    }
}

fn local_name(name: &[u8]) -> String {
    let s = String::from_utf8_lossy(name);
    let s = s.split(':').next_back().unwrap_or("");
    s.to_ascii_lowercase()
}

pub fn strip_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rss_items() {
        let xml = br#"<rss version="2.0"><channel><title>Calls</title><item>
            <title>Call for Papers: AI</title><link>https://ex.org/cfp</link>
            <description>&lt;p&gt;Submit by May&lt;/p&gt;</description>
            <pubDate>Mon, 01 Dec 2025 00:00:00 GMT</pubDate>
            <category>AI</category></item></channel></rss>"#;
        let f = parse_feed(xml).unwrap();
        assert_eq!(f.title, "Calls");
        assert_eq!(f.items.len(), 1);
        assert_eq!(f.items[0].title, "Call for Papers: AI");
        assert_eq!(f.items[0].link, "https://ex.org/cfp");
        assert!(f.items[0].summary.contains("Submit by May"));
        assert_eq!(f.items[0].categories, vec!["AI"]);
    }

    #[test]
    fn parses_atom_entries() {
        let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>A</title><entry>
        <title>Grant</title><link href="https://ex.org/g"/><summary>Grant call</summary>
        <id>urn:1</id><updated>2025-01-01T00:00:00Z</updated></entry></feed>"#;
        let f = parse_feed(xml).unwrap();
        assert_eq!(f.items[0].link, "https://ex.org/g");
        assert_eq!(f.items[0].guid, "urn:1");
    }

    #[test]
    fn parses_cdata_fields() {
        let xml = r#"<rss><channel><title>Feed</title><item>
        <title><![CDATA[Judul CDATA]]></title>
        <description><![CDATA[<p>Ringkasan</p>]]></description>
        </item></channel></rss>"#;
        let f = parse_feed(xml.as_bytes()).unwrap();
        assert_eq!(f.items.len(), 1);
        assert_eq!(f.items[0].title, "Judul CDATA");
        assert_eq!(f.items[0].summary, "Ringkasan");
    }
}
