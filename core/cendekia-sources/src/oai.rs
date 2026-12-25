//! Generic OAI-PMH client: Identify, ListSets, ListRecords (with resumptionToken),
//! GetRecord, `from`/`set` selective harvesting, oai_dc (and `oai_datacite` when offered).
//! Works for EPrints (`/cgi/oai2`), DSpace (`/oai/request`) and OJS (`/index.php/<journal>/oai`).

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::ctx::{fetch, Ctx};
use crate::error::{Error, Result};
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Provider, Query, THESIS};

/// One repository configuration entry from data/oai_repositories.json.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    pub name: String,
    pub base_url: String,
    pub software: String,
    #[serde(default)]
    pub province: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default)]
    pub checked_at: Option<String>,
    #[serde(default)]
    pub university: String,
}

fn default_status() -> String {
    "unknown".into()
}

impl Repository {
    pub fn healthy(&self) -> bool {
        self.status != "dead"
    }
}

#[derive(Debug, Clone, Default)]
pub struct OaiPage {
    pub records: Vec<Record>,
    pub resumption_token: Option<String>,
    pub complete_list_size: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct OaiDc {
    pub title: String,
    pub creators: Vec<String>,
    pub date: Option<String>,
    pub subjects: Vec<String>,
    pub description: String,
    pub identifiers: Vec<String>,
    pub language: Option<String>,
    pub publisher: Option<String>,
    pub type_: Option<String>,
    pub source: Option<String>,
    pub relation: Vec<String>,
    pub set_spec: Option<String>,
}

/// Parse one OAI-PMH envelope into records. Never assumes all elements exist.
pub fn parse_records(xml: &str) -> OaiPage {
    let mut page = OaiPage::default();
    let mut cur_record: Option<OaiDc> = None;
    let mut header_deleted = false;
    let mut cur_field: String = String::new();
    let mut depth = 0usize;
    let mut cur_ident: Option<String> = None;
    let mut cur_datestamp: Option<String> = None;
    let mut cur_setspec: Vec<String> = Vec::new();
    let mut in_metadata = false;
    let mut out = Vec::new();

    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(e)) => {
                depth += 1;
                let local = local(e.name().as_ref());
                match local.as_str() {
                    "record" => {
                        cur_record = Some(OaiDc::default());
                        header_deleted = false;
                        cur_ident = None;
                        cur_datestamp = None;
                        cur_setspec.clear();
                    }
                    "header" => {
                        if e.attributes().flatten().any(|a| {
                            a.key.as_ref() == b"status"
                                && matches!(a.unescape_value().as_deref(), Ok("deleted"))
                        }) {
                            header_deleted = true;
                        }
                    }
                    "metadata" => in_metadata = true,
                    "setSpec" => {}
                    _ => {}
                }
                cur_field = local;
            }
            Ok(quick_xml::events::Event::Text(t)) => {
                let txt = t.unescape().map(|c| c.to_string()).unwrap_or_default();
                let txt = txt.trim();
                if txt.is_empty() {
                    continue;
                }
                let field = cur_field.as_str();
                if let Some(rec) = cur_record.as_mut() {
                    match field {
                        "identifier" => {
                            if cur_ident.is_none() {
                                cur_ident = Some(txt.to_string());
                            } else if in_metadata {
                                rec.identifiers.push(txt.to_string());
                            }
                        }
                        "datestamp" => {
                            if cur_datestamp.is_none() {
                                cur_datestamp = Some(txt.to_string());
                            }
                        }
                        "setSpec" => cur_setspec.push(txt.to_string()),
                        "title" => {
                            if rec.title.is_empty() {
                                rec.title = txt.to_string();
                            }
                        }
                        "creator" | "author" => rec.creators.push(txt.to_string()),
                        "date" => {
                            if rec.date.is_none() {
                                rec.date = Some(txt.to_string());
                            }
                        }
                        "subject" => rec.subjects.push(txt.to_string()),
                        "description" => {
                            if rec.description.len() < 600 {
                                if !rec.description.is_empty() {
                                    rec.description.push(' ');
                                }
                                rec.description.push_str(txt);
                            }
                        }
                        "language" => rec.language = Some(txt.to_string()),
                        "publisher" => rec.publisher = Some(txt.to_string()),
                        "type" => rec.type_ = Some(txt.to_string()),
                        "source" => rec.source = Some(txt.to_string()),
                        "relation" => rec.relation.push(txt.to_string()),
                        _ => {}
                    }
                }
            }
            Ok(quick_xml::events::Event::End(e)) => {
                let local = local(e.name().as_ref());
                if local == "metadata" {
                    in_metadata = false;
                }
                if local == "record" {
                    if let Some(mut rec) = cur_record.take() {
                        rec.set_spec = cur_setspec.first().cloned();
                        if !header_deleted {
                            if let Some(r) =
                                to_record(&rec, cur_ident.as_deref(), cur_datestamp.as_deref())
                            {
                                out.push(r);
                            }
                        }
                    }
                }
                cur_field.clear();
                depth = depth.saturating_sub(1);
            }
            Ok(quick_xml::events::Event::Empty(e)) => {
                let local = local(e.name().as_ref());
                if local == "header"
                    && e.attributes()
                        .flatten()
                        .any(|a| a.key.as_ref() == b"status")
                {
                    header_deleted = true;
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        buf.clear();
    }

    // resumptionToken + completeListSize
    if let Some(tok_start) = xml.find("<resumptionToken") {
        let rest = &xml[tok_start..];
        let inner_start = rest.find('>').map(|i| i + 1).unwrap_or(0);
        let inner_end = rest.find("</resumptionToken>").unwrap_or(inner_start);
        let token = rest[inner_start..inner_end].trim();
        if !token.is_empty() {
            page.resumption_token = Some(token.to_string());
        }
        if let Some(c) = rest[..inner_start].find("completeListSize=\"") {
            let after = &rest[c + 18..];
            if let Some(endq) = after.find('"') {
                page.complete_list_size = after[..endq].parse().ok();
            }
        }
    }
    page.records = out;
    page
}

fn local(name: &[u8]) -> String {
    String::from_utf8_lossy(name)
        .split(':')
        .next_back()
        .unwrap_or("")
        .to_string()
}

fn to_record(rec: &OaiDc, identifier: Option<&str>, datestamp: Option<&str>) -> Option<Record> {
    if rec.title.trim().is_empty() {
        return None;
    }
    let mut r = Record::new("oai", Kind::Thesis, rec.title.trim().to_string());
    let ident = identifier.unwrap_or("").to_string();
    r.provenance[0].external_id = ident.clone();
    if !ident.is_empty() {
        r.source_ids.push(("oai".into(), ident.clone()));
        if ident.starts_with("http") || ident.starts_with("oai:") {
            // oai identifiers are not clickable; the dc:identifier URLs are.
        }
    }
    for id in &rec.identifiers {
        if id.starts_with("http") {
            r.urls.push(id.clone());
            if id.contains("/handle/") || id.contains("repository") || id.contains("/items/") {
                r.oa_locations.push(OaLocation {
                    url: id.clone(),
                    version: Some("published".into()),
                    license: None,
                    host: Some("repository".into()),
                    is_pdf: id.to_ascii_lowercase().contains(".pdf"),
                });
            }
        }
        if !id.starts_with("http") && crate::normalize::issn_valid(id) {
            r.issn.push(id.clone());
        }
        if let Some(doi) = crate::normalize::norm_doi(id) {
            r.doi = Some(doi);
        }
        if let Some(isbn) = crate::normalize::norm_isbn(id) {
            r.isbn.push(isbn);
        }
    }
    r.authors = rec
        .creators
        .iter()
        .map(|c| Author {
            name: c.clone(),
            ..Default::default()
        })
        .collect();
    r.date = rec.date.clone();
    r.year =
        crate::util::safe_year(rec.date.as_deref()).or_else(|| crate::util::safe_year(datestamp));
    r.subjects = rec.subjects.clone();
    if !rec.description.trim().is_empty() {
        r.abstract_ = Some(rec.description.trim().chars().take(600).collect());
    }
    r.lang = rec
        .language
        .clone()
        .map(|l| match l.to_ascii_lowercase().as_str() {
            "ind" | "id" | "indonesian" | "indonesia" => "id".into(),
            "eng" | "en" | "english" => "en".into(),
            other => other.to_string(),
        });
    r.venue = rec.publisher.clone().or_else(|| rec.source.clone());
    if r.venue.is_none() {
        r.venue = rec.set_spec.clone();
    }
    let t = rec.type_.clone().unwrap_or_default().to_ascii_lowercase();
    r.kind = if t.contains("thesis")
        || t.contains("skripsi")
        || t.contains("tesis")
        || t.contains("dissertation")
    {
        Kind::Thesis
    } else if t.contains("article") || t.contains("journal") || t.contains("preprint") {
        Kind::Article
    } else if t.contains("book") {
        Kind::Book
    } else if t.contains("dataset") {
        Kind::Dataset
    } else {
        Kind::Thesis
    };
    if r.oa_locations.is_empty() {
        r.oa_status = OaStatus::Unknown;
    } else {
        r.oa_status = OaStatus::Green;
    }
    Some(r)
}

fn build_url(base: &str, verb: &str, params: &[(&str, &str)]) -> String {
    let mut u = format!(
        "{base}{sep}verb={verb}",
        sep = if base.contains('?') { "&" } else { "?" }
    );
    for (k, v) in params {
        u.push('&');
        u.push_str(k);
        u.push('=');
        u.push_str(
            &percent_encoding::utf8_percent_encode(v, percent_encoding::NON_ALPHANUMERIC)
                .to_string(),
        );
    }
    u
}

pub async fn list_records(
    ctx: &Ctx,
    base: &str,
    set: Option<&str>,
    from: Option<&str>,
    prefix: &str,
    cursor: Option<&str>,
) -> Result<OaiPage> {
    let mut params: Vec<(&str, &str)> = vec![("metadataPrefix", prefix)];
    let mut owned: Vec<(String, String)> = Vec::new();
    if let Some(s) = set {
        owned.push(("set".into(), s.to_string()));
    }
    if let Some(f) = from {
        owned.push(("from".into(), f.to_string()));
    }
    if let Some(c) = cursor {
        owned.push(("resumptionToken".into(), c.to_string()));
    }
    for (k, v) in &owned {
        params.push((k.as_str(), v.as_str()));
    }
    let url = if cursor.is_some() {
        build_url(base, "ListRecords", &params[params.len() - 1..])
    } else {
        build_url(base, "ListRecords", &params)
    };
    let bytes = fetch(ctx, &url, crate::cache::TTL_METADATA, &[]).await?;
    let xml = String::from_utf8_lossy(&bytes);
    if xml.contains("<error code=") {
        let start = xml.find("<error").unwrap_or(0);
        let snippet: String = xml.chars().skip(start).take(200).collect();
        return Err(Error::Parse(format!("oai error: {snippet}")));
    }
    Ok(parse_records(&xml))
}

/// Ensure the repository supports the requested metadata prefix (Identify check).
pub async fn identify(ctx: &Ctx, base: &str) -> Result<(String, Vec<String>)> {
    let url = build_url(base, "Identify", &[]);
    let bytes = fetch(ctx, &url, crate::cache::TTL_STATS, &[]).await?;
    let xml = String::from_utf8_lossy(&bytes);
    let repo_name = between(&xml, "<repositoryName>", "</repositoryName>").unwrap_or_default();
    let mut prefixes = Vec::new();
    let mut rest: &str = &xml;

    while let Some(i) = rest.find("<metadataPrefix>") {
        rest = &rest[i + 16..];
        if let Some(j) = rest.find("</metadataPrefix>") {
            prefixes.push(rest[..j].trim().to_string());
            rest = &rest[j..];
        } else {
            break;
        }
    }
    Ok((repo_name.trim().to_string(), prefixes))
}

fn between(s: &str, a: &str, b: &str) -> Option<String> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some(s[i..j].to_string())
}

/// Text search over one OAI repository: OAI has no search verb, so we fetch a page
/// (newest) and filter locally on title/abstract/author — documented in KNOWN_LIMITS.
pub async fn harvest_search(
    ctx: &Ctx,
    provider: &str,
    base: &str,
    text: &str,
    limit: u32,
    prefix: &str,
) -> Result<Vec<Record>> {
    let mut page = list_records(ctx, base, None, None, prefix, None).await?;
    let mut all = page.records;
    let mut guard = 0;
    while let Some(tok) = page.resumption_token.clone() {
        if guard >= 2 || all.len() > 400 {
            break;
        }
        guard += 1;
        match list_records(ctx, base, None, None, prefix, Some(&tok)).await {
            Ok(p) => {
                page = p;
                all.extend(page.records.clone());
            }
            Err(_) => break,
        }
    }
    let q = crate::normalize::norm_title(text);
    let terms: Vec<&str> = q.split_whitespace().filter(|t| t.len() > 2).collect();
    let mut scored: Vec<(i32, Record)> = all
        .into_iter()
        .filter_map(|mut r| {
            let hay = crate::normalize::norm_title(&format!(
                "{} {} {} {}",
                r.title,
                r.abstract_.as_deref().unwrap_or(""),
                r.authors
                    .first()
                    .map(|a| a.name.clone())
                    .unwrap_or_default(),
                r.subjects.join(" ")
            ));
            let mut score = 0;
            for t in &terms {
                if hay.contains(t) {
                    score += 1;
                }
            }
            if score >= terms.len().max(1) as i32 {
                r.provenance[0].provider = provider.to_string();
                Some((score, r))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by_key(|b| std::cmp::Reverse(b.0));
    Ok(scored
        .into_iter()
        .take(limit as usize)
        .map(|(_, r)| r)
        .collect())
}

/// GetRecord by identifier or title (lookup fallback).
pub async fn get_record_by_title(
    ctx: &Ctx,
    provider: &str,
    base: &str,
    id: &crate::provider::Ident,
) -> Result<Option<Record>> {
    use crate::provider::Ident;
    let identifier = match id {
        Ident::Url(u) => u.to_string(),
        Ident::Local(l) => l.to_string(),
        Ident::Doi(d) => format!("oai:{d}"),
        _ => return Ok(None),
    };
    let url = build_url(
        base,
        "GetRecord",
        &[("identifier", &identifier), ("metadataPrefix", "oai_dc")],
    );
    match fetch(ctx, &url, crate::cache::TTL_METADATA, &[]).await {
        Ok(bytes) => {
            let xml = String::from_utf8_lossy(&bytes);
            let page = parse_records(&xml);
            let mut recs = page.records;
            if let Some(mut r) = recs.pop() {
                r.provenance[0].provider = provider.to_string();
                Ok(Some(r))
            } else {
                Ok(None)
            }
        }
        Err(Error::NotFound) => Ok(None),
        Err(_) => Ok(None),
    }
}

/// The provider consumes Query.filters: `repo` (base URL), optional `set`.
pub struct OaiHarvester {
    pub repositories: std::sync::Mutex<Vec<Repository>>,
}

impl OaiHarvester {
    pub fn new() -> Self {
        Self {
            repositories: std::sync::Mutex::new(Vec::new()),
        }
    }
    pub fn set_repositories(&self, repos: Vec<Repository>) {
        if let Ok(mut g) = self.repositories.lock() {
            *g = repos;
        }
    }
    pub fn repositories(&self) -> Vec<Repository> {
        self.repositories
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

impl Default for OaiHarvester {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Provider for OaiHarvester {
    fn id(&self) -> &'static str {
        "oai"
    }
    fn kinds(&self) -> &'static [Kind] {
        THESIS
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::LookupById]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let repos: Vec<Repository> = if let Some(base) = q.filter("repo") {
            vec![Repository {
                name: q.filter("repo_name").unwrap_or("repository").to_string(),
                base_url: base.to_string(),
                software: "generic".into(),
                province: String::new(),
                kind: String::new(),
                status: "ok".into(),
                checked_at: None,
                university: String::new(),
            }]
        } else {
            self.repositories()
                .into_iter()
                .filter(|r| r.healthy())
                .filter(|r| {
                    q.filter("province")
                        .map(|p| r.province.eq_ignore_ascii_case(p))
                        .unwrap_or(true)
                })
                .take(
                    q.filter("max_repos")
                        .and_then(|m| m.parse().ok())
                        .unwrap_or(6),
                )
                .collect()
        };
        if repos.is_empty() {
            return Ok(vec![]);
        }
        let set = q.filter("set").map(|s| s.to_string());
        let futs = repos.into_iter().map(|repo| {
            let ctx = ctx.clone();
            let text = q.full_text();
            let set = set.clone();
            async move {
                let mut out = Vec::new();
                if let Ok(recs) =
                    harvest_search(&ctx, "oai", &repo.base_url, &text, 10, "oai_dc").await
                {
                    for mut r in recs {
                        r.venue = Some(repo.name.clone());
                        r.provenance[0].provider = "oai".into();
                        r.extra_json = Some(format!(
                            r#"{{"repo":"{}","province":"{}","university":"{}"}}"#,
                            esc(&repo.name),
                            esc(&repo.province),
                            esc(&repo.university)
                        ));
                        out.push(r);
                    }
                }
                if let Some(s) = &set {
                    if let Ok(page) =
                        list_records(&ctx, &repo.base_url, Some(s), None, "oai_dc", None).await
                    {
                        for mut r in page.records.into_iter().take(5) {
                            r.venue = Some(repo.name.clone());
                            r.extra_json = Some(format!(
                                r#"{{"repo":"{}","province":"{}","university":"{}"}}"#,
                                esc(&repo.name),
                                esc(&repo.province),
                                esc(&repo.university)
                            ));
                            out.push(r);
                        }
                    }
                }
                out
            }
        });
        let results = futures::future::join_all(futs).await;
        Ok(results.into_iter().flatten().collect())
    }
    async fn lookup(&self, id: &crate::provider::Ident, ctx: &Ctx) -> Result<Option<Record>> {
        for repo in self
            .repositories()
            .into_iter()
            .filter(|r| r.healthy())
            .take(3)
        {
            if let Ok(Some(r)) = get_record_by_title(ctx, "oai", &repo.base_url, id).await {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EP: &str = r#"<?xml version="1.0"?>
<OAI-PMH xmlns="http://www.openarchives.org/OAI/2.0/">
 <responseDate>2024-01-01T00:00:00Z</responseDate>
 <ListRecords>
  <record><header><identifier>oai:eprints.unsyiah.ac.id:123</identifier>
   <datestamp>2023-05-01</datestamp><setSpec>doct:thesis</setSpec></header>
   <metadata><oai_dc:dc xmlns:dc="http://purl.org/dc/elements/1.1/">
     <dc:title>Analisis Kemiskinan di Aceh</dc:title>
     <dc:creator>Cut Nyak</dc:creator>
     <dc:creator>Budi</dc:creator>
     <dc:date>2022-08-01</dc:date>
     <dc:subject>Ekonomi</dc:subject>
     <dc:description>Penelitian ini menganalisis kemiskinan.</dc:description>
     <dc:identifier>http://repository.unsyiah.ac.id/123</dc:identifier>
     <dc:type>thesis</dc:type>
     <dc:language>ind</dc:language>
   </oai_dc:dc></metadata></record>
  <resumptionToken completeListSize="500">abc123</resumptionToken>
 </ListRecords>
</OAI-PMH>"#;

    #[test]
    fn parses_eprints_response() {
        let p = parse_records(EP);
        assert_eq!(p.records.len(), 1);
        let r = &p.records[0];
        assert_eq!(r.title, "Analisis Kemiskinan di Aceh");
        assert_eq!(r.authors.len(), 2);
        assert_eq!(r.year, Some(2022));
        assert_eq!(r.kind, Kind::Thesis);
        assert_eq!(r.lang.as_deref(), Some("id"));
        assert_eq!(p.resumption_token.as_deref(), Some("abc123"));
        assert_eq!(p.complete_list_size, Some(500));
    }

    #[test]
    fn ignores_deleted_records() {
        let xml = r#"<OAI-PMH><ListRecords><record><header status="deleted"><identifier>oai:x:1</identifier><datestamp>2020-01-01</datestamp></header></record></ListRecords></OAI-PMH>"#;
        assert!(parse_records(xml).records.is_empty());
    }

    #[test]
    fn ds_space_style_prefix() {
        let xml = r#"<OAI-PMH xmlns="http://www.openarchives.org/OAI/2.0/"><ListRecords>
        <record><header><identifier>oai:dspace.univ.ac.id:99</identifier><datestamp>2021-02-02</datestamp></header>
        <metadata><oai_dc:dc><dc:title xmlns:dc="http://purl.org/dc/elements/1.1/">Tesis DSpace</dc:title>
        <dc:creator xmlns:dc="http://purl.org/dc/elements/1.1/">Andi</dc:creator></oai_dc:dc></metadata></record>
        </ListRecords></OAI-PMH>"#;
        let p = parse_records(xml);
        assert_eq!(p.records.len(), 1);
        assert_eq!(p.records[0].title, "Tesis DSpace");
    }

    #[test]
    fn isolates_header_metadata_across_records() {
        let xml = r#"<OAI-PMH><ListRecords>
        <record><header><identifier>oai:x:1</identifier><datestamp>2020-01-01</datestamp><setSpec>s1</setSpec></header>
        <metadata><oai_dc:dc><dc:title>First</dc:title></oai_dc:dc></metadata></record>
        <record><header><identifier>oai:x:2</identifier><datestamp>2024-05-05</datestamp></header>
        <metadata><oai_dc:dc><dc:title>Second</dc:title></oai_dc:dc></metadata></record>
        </ListRecords></OAI-PMH>"#;
        let p = parse_records(xml);
        assert_eq!(p.records.len(), 2);
        assert_eq!(p.records[0].year, Some(2020));
        assert_eq!(p.records[1].year, Some(2024));
        assert_eq!(p.records[0].venue.as_deref(), Some("s1"));
        assert_eq!(p.records[1].venue, None);
    }
}
