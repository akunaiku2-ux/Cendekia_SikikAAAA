//! Europe PMC REST: search, OA full text (JATS), funding/COI snippets, correspondence email.

use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch, fetch_json, json_str, Ctx};
use crate::error::{Error, Result};
use crate::model::{Author, Kind, OaLocation, OaStatus, Record};
use crate::provider::{Cap, Caps, Ident, Provider, Query, ARTICLE};

pub const BASE: &str = "https://www.ebi.ac.uk/europepmc/webservices/rest";

pub struct EuropePmc;

fn map_result(v: &Value) -> Record {
    let title = json_str(v, &["title"])
        .unwrap_or("Untitled")
        .trim()
        .to_string();
    let mut r = Record::new("europe_pmc", Kind::Article, title);
    let id = json_str(v, &["id"]).unwrap_or_default().to_string();
    r.provenance[0].external_id = id.clone();
    if !id.is_empty() {
        r.source_ids.push(("europe_pmc".into(), id.clone()));
    }
    if let Some(pmid) = json_str(v, &["pmid"]) {
        r.source_ids.push(("pmid".into(), pmid.to_string()));
    }
    if let Some(pmcid) = json_str(v, &["pmcid"]) {
        r.source_ids.push(("pmcid".into(), pmcid.to_string()));
    }
    if let Some(doi) = json_str(v, &["doi"]) {
        r.doi = crate::normalize::norm_doi(doi);
        if let Some(d) = &r.doi {
            r.urls.push(format!("https://doi.org/{d}"));
        }
    }
    r.year = v
        .get("pubYear")
        .and_then(|y| y.as_str())
        .and_then(|s| s.parse().ok());
    r.abstract_ = json_str(v, &["abstractText"]).map(crate::rss::strip_html);
    r.venue = json_str(v, &["journalTitle"]).map(|s| s.to_string());
    r.citation_count = v.get("citedByCount").and_then(|x| x.as_i64());
    if let Some(auths) = v
        .get("authorList")
        .and_then(|a| a.get("author"))
        .and_then(|x| x.as_array())
    {
        for a in auths {
            let name = json_str(a, &["fullName"])
                .or_else(|| json_str(a, &["collectiveName"]))
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                continue;
            }
            r.authors.push(Author {
                name,
                orcid: json_str(a, &["authorId", "value"])
                    .filter(|_| json_str(a, &["authorId", "type"]) == Some("ORCID"))
                    .map(|s| s.to_string()),
                affiliation: json_str(a, &["affiliation"]).map(|s| s.to_string()),
                country: None,
                email: None,
            });
        }
    }
    if json_str(v, &["isOpenAccess"]) == Some("Y") {
        r.oa_status = OaStatus::Green;
        if let Some(pmcid) = r
            .source_ids
            .iter()
            .find(|(k, _)| k == "pmcid")
            .map(|(_, v)| v.clone())
        {
            r.oa_locations.push(OaLocation {
                url: format!(
                    "https://www.ebi.ac.uk/europepmc/webservices/rest/{pmcid}/fullTextXML"
                ),
                version: Some("published".into()),
                license: json_str(v, &["license"]).map(|s| s.to_string()),
                host: Some("europe_pmc".into()),
                is_pdf: false,
            });
        }
    }
    r.license = json_str(v, &["license"]).map(|s| s.to_string());
    if let Some(mesh) = v
        .get("meshHeadingList")
        .and_then(|m| m.get("meshHeading"))
        .and_then(|x| x.as_array())
    {
        r.subjects = mesh
            .iter()
            .filter_map(|m| json_str(m, &["descriptorName"]).map(|s| s.to_string()))
            .collect();
    }
    r.lang = Some("en".into());
    r
}

pub async fn search(
    ctx: &Ctx,
    q: &str,
    page: u32,
    page_size: u32,
    only_oa: bool,
) -> Result<Vec<Record>> {
    if q.trim().is_empty() {
        return Ok(vec![]);
    }
    let query = if only_oa {
        format!("({q}) AND OPEN_ACCESS:Y")
    } else {
        format!("({q})")
    };
    let page_param = if page <= 1 {
        "cursorMark=*".to_string()
    } else {
        format!("page={page}")
    };
    let url = format!(
        "{BASE}/search?query={}&format=json&pageSize={}&resultType=core&{page_param}",
        percent_encoding::utf8_percent_encode(&query, percent_encoding::NON_ALPHANUMERIC),
        page_size.clamp(1, 50),
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_METADATA).await?;
    let mut out = Vec::new();
    if let Some(arr) = v
        .get("resultList")
        .and_then(|r| r.get("result"))
        .and_then(|x| x.as_array())
    {
        for r0 in arr {
            out.push(map_result(r0));
        }
    }
    Ok(out)
}

/// Raw JATS XML of an open-full-text article (F24, F17, F18, F10).
pub async fn full_text_xml(ctx: &Ctx, pmcid: &str) -> Result<String> {
    let url = format!("{BASE}/{pmcid}/fullTextXML");
    let bytes = fetch(ctx, &url, crate::cache::TTL_METADATA, &[]).await?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

/// COI / funding statements extracted verbatim from JATS (F17).
#[derive(Debug, Clone, Default)]
pub struct FrontMatter {
    pub coi: Option<String>,
    pub funding: Option<String>,
    pub corresp_email: Option<String>,
    pub license: Option<String>,
}

pub fn parse_front_matter(xml: &str) -> FrontMatter {
    let mut fm = FrontMatter::default();
    let Ok(doc) = MiniDoc::parse(xml) else {
        return fm;
    };
    for sec in doc.descendants().filter(|n| n.has_tag_name("sec")) {
        let title = sec
            .subtree(&doc)
            .find(|c| c.has_tag_name("title"))
            .map(|t| t.text().unwrap_or_default().to_ascii_lowercase())
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let body: String = sec
            .subtree(&doc)
            .filter(|n| n.has_tag_name("p"))
            .map(|n| n.text.clone())
            .collect::<Vec<_>>()
            .join(" ");
        if title.contains("conflict")
            || title.contains("competing")
            || title.contains("kepentingan")
        {
            fm.coi = Some(body.trim().chars().take(1500).collect());
        } else if title.contains("funding")
            || title.contains("acknowledg")
            || title.contains("pendanaan")
        {
            fm.funding = Some(body.trim().chars().take(1500).collect());
        }
    }
    for corresp in doc.descendants().filter(|n| n.has_tag_name("corresp")) {
        if let Some(email) = corresp.subtree(&doc).find(|n| n.has_tag_name("email")) {
            fm.corresp_email = email.text().map(|s| s.to_string());
            break;
        }
    }
    for lic in doc.descendants().filter(|n| n.has_tag_name("license")) {
        if let Some(href) = lic.attribute("href") {
            fm.license = Some(crate::license::license_id_from_url(href));
            break;
        }
    }
    fm
}

pub struct MiniDoc {
    nodes: Vec<MiniNode>,
}

pub struct MiniNode {
    pub name: String,
    pub text: String,
    pub attrs: Vec<(String, String)>,
    pub parent: Option<usize>,
    pub depth: usize,
}

impl MiniDoc {
    fn parse(xml: &str) -> std::result::Result<Self, ()> {
        use quick_xml::events::Event;
        let mut reader = quick_xml::Reader::from_str(xml);
        reader.config_mut().trim_text(true);
        let mut nodes: Vec<MiniNode> = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(e)) => {
                    let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                    let attrs = e
                        .attributes()
                        .flatten()
                        .map(|a| {
                            (
                                String::from_utf8_lossy(a.key.as_ref()).to_string(),
                                a.unescape_value()
                                    .map(|v| v.to_string())
                                    .unwrap_or_default(),
                            )
                        })
                        .collect();
                    let parent = stack.last().copied();
                    let depth = stack.len();
                    nodes.push(MiniNode {
                        name,
                        text: String::new(),
                        attrs,
                        parent,
                        depth,
                    });
                    stack.push(nodes.len() - 1);
                }
                Ok(Event::Empty(e)) => {
                    let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                    let attrs = e
                        .attributes()
                        .flatten()
                        .map(|a| {
                            (
                                String::from_utf8_lossy(a.key.as_ref()).to_string(),
                                a.unescape_value()
                                    .map(|v| v.to_string())
                                    .unwrap_or_default(),
                            )
                        })
                        .collect();
                    let parent = stack.last().copied();
                    let depth = stack.len();
                    nodes.push(MiniNode {
                        name,
                        text: String::new(),
                        attrs,
                        parent,
                        depth,
                    });
                }
                Ok(Event::Text(t)) => {
                    if let Some(&top) = stack.last() {
                        let s = t.unescape().map(|c| c.to_string()).unwrap_or_default();
                        if !s.trim().is_empty() {
                            if !nodes[top].text.is_empty() {
                                nodes[top].text.push(' ');
                            }
                            nodes[top].text.push_str(s.trim());
                        }
                    }
                }
                Ok(Event::End(_)) => {
                    stack.pop();
                }
                Ok(Event::Eof) => break,
                _ => {}
            }
            buf.clear();
        }
        if nodes.is_empty() {
            return Err(());
        }
        Ok(MiniDoc { nodes })
    }

    fn descendants(&self) -> impl Iterator<Item = &MiniNode> {
        self.nodes.iter()
    }
}

impl MiniNode {
    fn has_tag_name(&self, n: &str) -> bool {
        self.name == n
    }
    fn text(&self) -> Option<&str> {
        if self.text.is_empty() {
            None
        } else {
            Some(&self.text)
        }
    }
    fn attribute(&self, k: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(a, _)| a == k)
            .map(|(_, v)| v.as_str())
    }
    fn subtree<'a>(&'a self, doc: &'a MiniDoc) -> impl Iterator<Item = &'a MiniNode> {
        let start = doc
            .nodes
            .iter()
            .position(|n| std::ptr::eq(n, self))
            .unwrap_or(0);
        let depth = self.depth;
        doc.nodes[start..]
            .iter()
            .take_while(move |n| n.depth >= depth)
            .filter(move |n| n.depth > depth)
    }
}

#[async_trait]
impl Provider for EuropePmc {
    fn id(&self) -> &'static str {
        "europe_pmc"
    }
    fn kinds(&self) -> &'static [Kind] {
        ARTICLE
    }
    fn capabilities(&self) -> Caps {
        &[
            Cap::Search,
            Cap::LookupById,
            Cap::OaLocations,
            Cap::FullText,
        ]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        search(
            ctx,
            &q.full_text(),
            q.page,
            q.page_size.clamp(1, 50),
            q.only_oa,
        )
        .await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        let query = match id {
            Ident::Doi(d) => format!("DOI:\"{d}\""),
            Ident::Pmid(p) => format!("EXT_ID:{p}"),
            _ => return Ok(None),
        };
        let url = format!(
            "{BASE}/search?query={}&format=json&resultType=core&pageSize=1",
            percent_encoding::utf8_percent_encode(&query, percent_encoding::NON_ALPHANUMERIC)
        );
        match fetch_json(ctx, &url, crate::cache::TTL_METADATA).await {
            Ok(v) => Ok(v
                .get("resultList")
                .and_then(|r| r.get("result"))
                .and_then(|x| x.as_array())
                .and_then(|a| a.first())
                .map(map_result)),
            Err(Error::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_coi_and_email() {
        let xml = r#"<article><front><article-meta>
          <contrib-group><contrib><email>x@y.id</email></contrib></contrib-group>
          <corresp id="c1">Correspondence: <email>author@univ.ac.id</email></corresp>
          </article-meta></front>
          <body><sec><title>Conflict of interest</title><p>The authors declare no conflict of interest.</p></sec></body></article>"#;
        let fm = parse_front_matter(xml);
        assert_eq!(fm.corresp_email.as_deref(), Some("author@univ.ac.id"));
        assert!(fm.coi.unwrap().to_lowercase().contains("conflict"));
    }
}
