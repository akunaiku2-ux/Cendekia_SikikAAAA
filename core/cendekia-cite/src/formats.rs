//! Interchange: BibTeX, RIS, CSL-JSON (import + export), CSV, and .docx export of
//! reference lists. Parsers are tolerant and keep every record's DOI when present.

use cendekia_sources::model::{Author, Kind, Record};

// ── Export ────────────────────────────────────────────────────────────────────

fn bibtex_escape(s: &str) -> String {
    s.replace('&', "\\&")
        .replace('%', "\\%")
        .replace('#', "\\#")
}

pub fn to_bibtex(records: &[Record], key_prefix: &str) -> String {
    let mut out = String::new();
    for (i, r) in records.iter().enumerate() {
        let entry = if r.kind == Kind::Book {
            "book"
        } else {
            "article"
        };
        let key = format!(
            "{prefix}{year}{i}",
            prefix = key_prefix,
            year = r.year.map(|y| y.to_string()).unwrap_or_else(|| "nd".into())
        );
        out.push_str(&format!("@{entry}{{{key},\n"));
        out.push_str(&format!("  title = {{{}}},\n", bibtex_escape(&r.title)));
        if !r.authors.is_empty() {
            let authors = r
                .authors
                .iter()
                .map(|a| {
                    let mut parts: Vec<&str> = a.name.split_whitespace().collect();
                    match parts.len() {
                        0 => String::new(),
                        1 => parts.join(" "),
                        _ => {
                            let family = parts.pop().unwrap_or_default();
                            format!("{family}, {}", parts.join(" "))
                        }
                    }
                })
                .filter(|n| !n.is_empty())
                .collect::<Vec<_>>()
                .join(" and ");
            out.push_str(&format!("  author = {{{}}},\n", bibtex_escape(&authors)));
        }
        if let Some(y) = r.year {
            out.push_str(&format!("  year = {{{y}}},\n"));
        }
        if let Some(v) = &r.venue {
            out.push_str(&format!("  journal = {{{}}},\n", bibtex_escape(v)));
        }
        if let Some(d) = &r.doi {
            out.push_str(&format!("  doi = {{{d}}},\n"));
        }
        if let Some(u) = r.urls.first() {
            out.push_str(&format!("  url = {{{u}}},\n"));
        }
        out.push_str("}\n\n");
    }
    out
}

pub fn to_ris(records: &[Record]) -> String {
    let mut out = String::new();
    for r in records {
        out.push_str(if r.kind == Kind::Book {
            "TY  - BOOK\n"
        } else {
            "TY  - JOUR\n"
        });
        out.push_str(&format!("TI  - {}\n", r.title));
        for a in &r.authors {
            let mut parts: Vec<&str> = a.name.split_whitespace().collect();
            if parts.len() > 1 {
                let family = parts.pop().unwrap_or_default();
                out.push_str(&format!("AU  - {family}, {}\n", parts.join(" ")));
            } else {
                out.push_str(&format!("AU  - {}\n", a.name));
            }
        }
        if let Some(y) = r.year {
            out.push_str(&format!("PY  - {y}\n"));
        }
        if let Some(v) = &r.venue {
            out.push_str(&format!("JO  - {v}\n"));
        }
        if let Some(d) = &r.doi {
            out.push_str(&format!("DO  - {d}\n"));
        }
        for u in r.urls.iter().take(1) {
            out.push_str(&format!("UR  - {u}\n"));
        }
        out.push_str("ER  - \n\n");
    }
    out
}

/// Format records as Zotero Web API v3 item objects (`POST /users/<id>/items`).
pub fn to_zotero_items(records: &[Record]) -> Vec<serde_json::Value> {
    records
        .iter()
        .map(|r| {
            let item_type = match r.kind {
                Kind::Article | Kind::Journal => "journalArticle",
                Kind::Book => "book",
                Kind::Thesis => "thesis",
                Kind::Dataset => "dataset",
                Kind::Software => "computerProgram",
                Kind::ConferencePaper => "conferencePaper",
                Kind::Preprint | Kind::PreprintServer => "preprint",
                Kind::Gov => "statute",
                Kind::Other => "document",
            };
            let creators: Vec<serde_json::Value> = r
                .authors
                .iter()
                .filter_map(|a| {
                    let trimmed = a.name.trim();
                    if trimmed.is_empty() {
                        return None;
                    }
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.len() > 1 {
                        let last = parts[parts.len() - 1];
                        let first = parts[..parts.len() - 1].join(" ");
                        Some(serde_json::json!({
                            "creatorType": "author",
                            "firstName": first,
                            "lastName": last,
                        }))
                    } else {
                        Some(serde_json::json!({
                            "creatorType": "author",
                            "name": trimmed,
                        }))
                    }
                })
                .collect();
            let mut m = serde_json::Map::new();
            m.insert("itemType".into(), serde_json::json!(item_type));
            m.insert("title".into(), serde_json::json!(r.title));
            m.insert("creators".into(), serde_json::Value::Array(creators));
            if let Some(date) = r.date.as_deref().filter(|d| !d.trim().is_empty()) {
                m.insert("date".into(), serde_json::json!(date));
            } else if let Some(y) = r.year {
                m.insert("date".into(), serde_json::json!(y.to_string()));
            }
            if let Some(venue) = r.venue.as_deref().filter(|v| !v.trim().is_empty()) {
                let field = match r.kind {
                    Kind::Book | Kind::Gov => "publisher",
                    Kind::Thesis => "university",
                    Kind::ConferencePaper => "proceedingsTitle",
                    _ => "publicationTitle",
                };
                m.insert(field.into(), serde_json::json!(venue));
            }
            if let Some(doi) = r.doi.as_deref().filter(|d| !d.trim().is_empty()) {
                if matches!(
                    r.kind,
                    Kind::Article
                        | Kind::Journal
                        | Kind::ConferencePaper
                        | Kind::Preprint
                        | Kind::PreprintServer
                ) {
                    m.insert("DOI".into(), serde_json::json!(doi));
                } else {
                    m.insert("extra".into(), serde_json::json!(format!("DOI: {doi}")));
                }
            }
            if r.kind == Kind::Book {
                if let Some(isbn) = r.isbn.first().filter(|s| !s.trim().is_empty()) {
                    m.insert("ISBN".into(), serde_json::json!(isbn));
                }
            } else if matches!(r.kind, Kind::Article | Kind::Journal) {
                if let Some(issn) = r.issn.first().filter(|s| !s.trim().is_empty()) {
                    m.insert("ISSN".into(), serde_json::json!(issn));
                }
            }
            if let Some(url) = r.urls.first().filter(|u| !u.trim().is_empty()) {
                m.insert("url".into(), serde_json::json!(url));
            }
            if let Some(abs) = r.abstract_.as_deref().filter(|a| !a.trim().is_empty()) {
                m.insert("abstractNote".into(), serde_json::json!(abs));
            }
            if let Some(lang) = r.lang.as_deref().filter(|l| !l.trim().is_empty()) {
                m.insert("language".into(), serde_json::json!(lang));
            }
            serde_json::Value::Object(m)
        })
        .collect()
}

pub fn to_csl_json(records: &[Record]) -> serde_json::Value {
    let items: Vec<serde_json::Value> = records
        .iter()
        .map(|r| {
            let ty = match r.kind {
                Kind::Book => "book",
                Kind::Dataset => "dataset",
                Kind::Thesis => "thesis",
                Kind::Article => "article-journal",
                Kind::Preprint => "article",
                _ => "document",
            };
            serde_json::json!({
                "id": r.id_internal,
                "type": ty,
                "title": r.title,
                "author": r.authors.iter().map(|a| serde_json::json!({"literal": a.name, "family": a.name.rsplit(' ').next().unwrap_or(&a.name), "given": a.name.split_whitespace().take(a.name.split_whitespace().count().saturating_sub(1)).collect::<Vec<_>>().join(" ")})).collect::<Vec<_>>(),
                "issued": r.year.map(|y| serde_json::json!({"date-parts": [[y]]})),
                "container-title": r.venue,
                "DOI": r.doi,
                "ISBN": r.isbn.first(),
                "URL": r.urls.first(),
                "publisher": r.venue,
                "abstract": r.abstract_,
                "language": r.lang,
            })
        })
        .collect();
    serde_json::Value::Array(items)
}

pub fn to_csv(records: &[Record]) -> String {
    let mut out = String::from("title,authors,year,venue,doi,type,url\n");
    for r in records {
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        out.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            esc(&r.title),
            esc(&r
                .authors
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
                .join("; ")),
            r.year.map(|y| y.to_string()).unwrap_or_default(),
            esc(r.venue.as_deref().unwrap_or("")),
            esc(r.doi.as_deref().unwrap_or("")),
            r.kind.as_str(),
            esc(r.urls.first().map(|s| s.as_str()).unwrap_or("")),
        ));
    }
    out
}

// ── Import ────────────────────────────────────────────────────────────────────

fn parse_bibtex_fields(body: &str) -> Vec<(String, String)> {
    // `body` is everything after the entry key, e.g. "title = {X}, year = {2020}".
    // Values may themselves be braced ("A {DNA} Study"), so only depth-0 commas split.
    let mut fields = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    let mut parts: Vec<String> = Vec::new();
    for c in body.chars() {
        match c {
            '{' => {
                depth += 1;
                cur.push(c);
            }
            '}' => {
                depth -= 1;
                cur.push(c);
            }
            ',' if depth <= 0 => {
                parts.push(cur.clone());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur);
    }
    for p in parts {
        if let Some((k, v)) = p.split_once('=') {
            let value = v.trim().trim_matches(['{', '}', '"']).to_string();
            fields.push((k.trim().to_ascii_lowercase(), value));
        }
    }
    fields
}

fn find_matching_brace(s: &str, open_idx: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut escaped = false;
    for (rel, ch) in s[open_idx..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open_idx + rel);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn from_bibtex(text: &str) -> Vec<Record> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        rest = &rest[at + 1..];
        let Some(open) = rest.find('{') else { break };
        let Some(close) = find_matching_brace(rest, open) else {
            break;
        };
        let entry_type = rest[..open].trim().to_ascii_lowercase();
        let body = &rest[open + 1..close];
        let body_trim = body.trim();
        rest = &rest[close + 1..];
        if entry_type.contains("comment") || entry_type.contains("string") {
            continue;
        }
        // key until first comma
        let Some(comma) = body_trim.find(',') else {
            continue;
        };
        let fields = parse_bibtex_fields(&body_trim[comma + 1..]);
        let title = fields
            .iter()
            .find(|(k, _)| k == "title")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let kind = if entry_type.contains("book") {
            Kind::Book
        } else {
            Kind::Article
        };
        let mut r = Record::new("import", kind, title);
        if let Some((_, authors)) = fields.iter().find(|(k, _)| k == "author") {
            r.authors = authors
                .split(" and ")
                .filter(|n| !n.trim().is_empty())
                .map(|n| Author {
                    name: n
                        .trim()
                        .replace(',', " ")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" "),
                    ..Default::default()
                })
                .collect();
        }
        r.year = fields
            .iter()
            .find(|(k, _)| k == "year")
            .and_then(|(_, v)| v.trim().parse().ok());
        r.venue = fields
            .iter()
            .find(|(k, _)| k == "journal" || k == "booktitle" || k == "publisher")
            .map(|(_, v)| v.clone());
        r.doi = fields
            .iter()
            .find(|(k, _)| k == "doi")
            .and_then(|(_, v)| cendekia_sources::normalize::norm_doi(v));
        if let Some((_, u)) = fields.iter().find(|(k, _)| k == "url") {
            r.urls.push(u.clone());
        }
        r.compute_id();
        out.push(r);
    }
    out
}

pub fn from_ris(text: &str) -> Vec<Record> {
    let mut out = Vec::new();
    let mut cur: Option<Record> = None;
    for line in text.lines() {
        let Some((tag, value)) = line.split_once("  - ") else {
            continue;
        };
        let tag = tag.trim();
        let value = value.trim();
        match tag {
            "TY" => {
                let kind = if value == "BOOK" {
                    Kind::Book
                } else {
                    Kind::Article
                };
                cur = Some(Record::new("import", kind, String::new()));
            }
            "TI" | "T1" => {
                if let Some(r) = cur.as_mut() {
                    r.title = value.to_string();
                }
            }
            "AU" | "A1" => {
                if let Some(r) = cur.as_mut() {
                    r.authors.push(Author {
                        name: value
                            .replace(',', " ")
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" "),
                        ..Default::default()
                    });
                }
            }
            "PY" | "Y1" => {
                if let Some(r) = cur.as_mut() {
                    r.year = value[..4.min(value.len())].parse().ok();
                }
            }
            "JO" | "JF" | "T2" => {
                if let Some(r) = cur.as_mut() {
                    r.venue = Some(value.to_string());
                }
            }
            "DO" => {
                if let Some(r) = cur.as_mut() {
                    r.doi = cendekia_sources::normalize::norm_doi(value);
                }
            }
            "UR" => {
                if let Some(r) = cur.as_mut() {
                    r.urls.push(value.to_string());
                }
            }
            "ER" => {
                if let Some(r) = cur.take() {
                    if !r.title.is_empty() {
                        out.push(r);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

pub fn from_csl_json(text: &str) -> Vec<Record> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return vec![];
    };
    let arr = if v.is_array() {
        v.as_array().cloned().unwrap_or_default()
    } else {
        vec![v]
    };
    let mut out = Vec::new();
    for item in arr {
        let title = item
            .get("title")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string();
        if title.is_empty() {
            continue;
        }
        let mut r = Record::new("import", Kind::Article, title);
        if let Some(a) = item.get("author").and_then(|a| a.as_array()) {
            for x in a {
                let name = x
                    .get("literal")
                    .and_then(|l| l.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| {
                        let given = x.get("given").and_then(|g| g.as_str()).unwrap_or("");
                        let family = x.get("family").and_then(|f| f.as_str()).unwrap_or("");
                        if family.is_empty() {
                            None
                        } else {
                            Some(format!("{given} {family}").trim().to_string())
                        }
                    });
                if let Some(n) = name {
                    r.authors.push(Author {
                        name: n,
                        ..Default::default()
                    });
                }
            }
        }
        r.year = item
            .get("issued")
            .and_then(|i| i.get("date-parts"))
            .and_then(|d| d.get(0))
            .and_then(|p| p.as_array())
            .and_then(|a| a.first())
            .and_then(|y| y.as_i64())
            .map(|y| y as i32);
        r.venue = item
            .get("container-title")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string());
        r.doi = item
            .get("DOI")
            .and_then(|s| s.as_str())
            .and_then(cendekia_sources::normalize::norm_doi);
        if let Some(u) = item.get("URL").and_then(|s| s.as_str()) {
            r.urls.push(u.to_string());
        }
        if let Some(isbn) = item
            .get("ISBN")
            .and_then(|s| s.as_str())
            .and_then(cendekia_sources::normalize::norm_isbn)
        {
            r.isbn.push(isbn);
        }
        out.push(r);
    }
    out
}

/// Minimal DOCX writer for reference lists (F36/F25 export). OOXML with one paragraph
/// per entry; no third-party dependency, no template files.
pub fn bibliography_docx(records: &[Record], style: &str) -> Vec<u8> {
    let entries = crate::csl::bibliography(records, style);
    let mut body = String::new();
    body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Daftar Pustaka</w:t></w:r></w:p>"#);
    for e in entries {
        body.push_str("<w:p><w:r><w:t xml:space=\"preserve\">");
        body.push_str(&xml_escape(&e));
        body.push_str("</w:t></w:r></w:p>");
    }
    crate::docx::build_docx(&body)
}

pub(crate) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Record {
        let mut r = Record::new("x", Kind::Article, "Poverty Study");
        r.authors = vec![Author {
            name: "Budi Santoso".into(),
            ..Default::default()
        }];
        r.year = Some(2020);
        r.venue = Some("Jurnal".into());
        r.doi = Some("10.1/abc".into());
        r
    }

    #[test]
    fn bibtex_roundtrip() {
        let out = to_bibtex(&[sample()], "ref");
        let back = from_bibtex(&out);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].title, "Poverty Study");
        assert_eq!(back[0].doi.as_deref(), Some("10.1/abc"));
    }

    #[test]
    fn ris_roundtrip() {
        let out = to_ris(&[sample()]);
        let back = from_ris(&out);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].authors[0].name, "Santoso Budi");
    }

    #[test]
    fn csl_json_roundtrip() {
        let v = to_csl_json(&[sample()]);
        let back = from_csl_json(&v.to_string());
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].year, Some(2020));
    }

    #[test]
    fn docx_is_a_zip() {
        let bytes = bibliography_docx(&[sample()], "apa");
        assert_eq!(&bytes[..2], b"PK");
    }

    #[test]
    fn zotero_items_use_valid_item_types_and_creators() {
        let mut r = sample();
        r.urls = vec!["https://example.org/paper".into()];
        let items = to_zotero_items(&[r]);
        assert_eq!(items.len(), 1);
        let obj = &items[0];
        assert_eq!(obj["itemType"], "journalArticle");
        assert_eq!(obj["title"], "Poverty Study");
        assert_eq!(obj["date"], "2020");
        assert_eq!(obj["DOI"], "10.1/abc");
        assert_eq!(obj["publicationTitle"], "Jurnal");
        assert_eq!(obj["url"], "https://example.org/paper");
        assert_eq!(obj["creators"][0]["firstName"], "Budi");
        assert_eq!(obj["creators"][0]["lastName"], "Santoso");
    }

    #[test]
    fn bibtex_parses_multiple_entries_with_crlf_or_nested_braces() {
        let bib = "@article{k1,\r\n  author = {Budi Santoso},\r\n  title = {Study of {DNA} in Aceh},\r\n  year = {2022}\r\n}\r\n@book{k2, title = {Second Entry}, year = {2023}}";
        let recs = from_bibtex(bib);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].title, "Study of {DNA} in Aceh");
        assert_eq!(recs[0].year, Some(2022));
        assert_eq!(recs[1].title, "Second Entry");
        assert_eq!(recs[1].kind, Kind::Book);
        assert_eq!(recs[1].year, Some(2023));
    }
}
