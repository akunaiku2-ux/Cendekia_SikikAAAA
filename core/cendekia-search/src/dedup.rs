//! Deduplication (F07): strong keys (DOI, ISBN-13, arXiv, PMID) then weak keys
//! (normalized title + first-author surname + year ±1 with Jaro-Winkler ≥ 0.94).
//! Merged records prefer the richest field set and keep provenance for every field.

use std::collections::HashMap;

use cendekia_sources::model::Record;
use cendekia_sources::normalize::{jaro_winkler, norm_doi, norm_title};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StrongKey {
    Doi(String),
    Isbn(String),
    Arxiv(String),
    Pmid(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WeakKey {
    pub title: String,
    pub surname: String,
}

pub fn strong_keys(r: &Record) -> Vec<StrongKey> {
    let mut keys = Vec::new();
    if let Some(d) = r.doi.as_deref().and_then(norm_doi) {
        keys.push(StrongKey::Doi(d));
    }
    for i in &r.isbn {
        if let Some(n) = cendekia_sources::normalize::norm_isbn(i) {
            keys.push(StrongKey::Isbn(n));
        }
    }
    for (p, v) in &r.source_ids {
        match p.as_str() {
            "arxiv" => keys.push(StrongKey::Arxiv(
                v.split('v').next().unwrap_or(v).to_string(),
            )),
            "pmid" => keys.push(StrongKey::Pmid(v.clone())),
            _ => {}
        }
    }
    keys
}

pub fn weak_key(r: &Record) -> Option<WeakKey> {
    let title = norm_title(&r.title);
    if title.len() < 12 {
        return None;
    }
    Some(WeakKey {
        title,
        surname: r
            .first_author_surname()
            .map(|s| cendekia_sources::normalize::norm_name(&s))
            .unwrap_or_default(),
    })
}

/// Merge `other` into `base`, filling empty fields and appending provenance.
/// Both records are kept intact in `source_ids` so the UI can show all versions.
pub fn merge(base: &mut Record, other: Record) {
    macro_rules! fill {
        ($field:ident) => {
            if base.$field.is_none() {
                base.$field = other.$field.clone();
            }
        };
    }
    fill!(doi);
    fill!(year);
    fill!(date);
    fill!(venue);
    fill!(abstract_);
    fill!(lang);
    fill!(license);
    fill!(title_alt);
    fill!(is_retracted);
    fill!(retraction_info);
    fill!(citation_count);
    if base.title.len() < other.title.len() && base.title.len() < 40 {
        base.title = other.title.clone();
    }
    if base.authors.len() < other.authors.len() {
        base.authors = other.authors.clone();
    }
    if base.subjects.len() < other.subjects.len() {
        base.subjects = other.subjects.clone();
    }
    if base.isbn.is_empty() {
        base.isbn = other.isbn.clone();
    }
    if base.issn.is_empty() {
        base.issn = other.issn.clone();
    }
    for u in other.urls {
        if !base.urls.contains(&u) {
            base.urls.push(u);
        }
    }
    if base.funders.is_empty() {
        base.funders = other.funders.clone();
    }
    for loc in other.oa_locations {
        if !base.oa_locations.iter().any(|l| l.url == loc.url) {
            base.oa_locations.push(loc);
        }
    }
    if base.oa_status == cendekia_sources::model::OaStatus::Unknown {
        base.oa_status = other.oa_status;
    }
    // Keep the provenance trail: every provider that supplied the merged record
    // (with or without an external id) stays queryable on the survivor.
    let mut incoming = other.source_ids.clone();
    for prov in &other.provenance {
        if !incoming.iter().any(|(p, _)| p == &prov.provider) {
            incoming.push((prov.provider.clone(), prov.external_id.clone()));
        }
    }
    for (p, id) in incoming {
        if !base.source_ids.iter().any(|(bp, bi)| *bp == p && *bi == id) {
            base.source_ids.push((p, id));
        }
    }
    for p in other.provenance {
        if !base
            .provenance
            .iter()
            .any(|bp| bp.provider == p.provider && bp.external_id == p.external_id)
        {
            base.provenance.push(p);
        }
    }
    if base.citation_count.unwrap_or(0) < other.citation_count.unwrap_or(0) {
        base.citation_count = other.citation_count;
    }
}

pub struct DedupResult {
    pub merged: Vec<Record>,
    /// For each output record, the input records merged into it (for "all versions").
    pub groups: Vec<Vec<Record>>,
}

/// Deduplicate a list of records deterministically (order-stable by best rank score).
pub fn deduplicate(records: Vec<Record>) -> DedupResult {
    let mut strong_index: HashMap<StrongKey, usize> = HashMap::new();
    let mut out: Vec<Record> = Vec::new();
    let mut groups: Vec<Vec<Record>> = Vec::new();
    let mut weak_pending: Vec<usize> = Vec::new();

    for r in records {
        let keys = strong_keys(&r);
        let mut placed = None;
        for k in &keys {
            if let Some(&idx) = strong_index.get(k) {
                placed = Some(idx);
                break;
            }
        }
        if let Some(idx) = placed {
            groups[idx].push(r.clone());
            merge(&mut out[idx], r.clone());
            continue;
        }
        let wk = weak_key(&r);
        if let Some(wk) = &wk {
            let year = r.year.unwrap_or(0);
            for &idx in &weak_pending {
                let other_wk = weak_key(&out[idx]).unwrap_or(WeakKey {
                    title: String::new(),
                    surname: String::new(),
                });
                let other_year = out[idx].year.unwrap_or(0);
                if (other_year - year).abs() <= 1
                    && jaro_winkler(&wk.title, &other_wk.title) >= 0.94
                    && (wk.surname.is_empty()
                        || other_wk.surname.is_empty()
                        || wk.surname == other_wk.surname)
                {
                    groups[idx].push(r.clone());
                    merge(&mut out[idx], r.clone());
                    placed = Some(idx);
                    break;
                }
            }
        }
        if placed.is_some() {
            continue;
        }
        let idx = out.len();
        for k in keys {
            strong_index.entry(k).or_insert(idx);
        }
        if wk.is_some() {
            weak_pending.push(idx);
        }
        groups.push(vec![r.clone()]);
        out.push(r);
    }
    for (i, r) in out.iter_mut().enumerate() {
        if r.id_internal.is_empty() {
            if let Some(doi) = &r.doi {
                r.id_internal = format!("doi-{}", cendekia_sources::model::sanitize_key(doi));
            } else {
                r.id_internal = format!("m-{i}");
            }
        }
    }
    DedupResult {
        merged: out,
        groups,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cendekia_sources::model::{Author, Kind};

    fn rec(provider: &str, title: &str, doi: Option<&str>, year: i32, cites: i64) -> Record {
        let mut r = Record::new(provider, Kind::Article, title);
        r.doi = doi.map(|d| d.to_string());
        r.year = Some(year);
        r.citation_count = Some(cites);
        r.authors = vec![Author {
            name: "Budi Santoso".into(),
            ..Default::default()
        }];
        r
    }

    #[test]
    fn merges_same_doi_different_case() {
        let a = rec("openalex", "Poverty in Aceh", Some("10.1/ABC"), 2020, 5);
        let b = rec(
            "crossref",
            "Poverty in Aceh: A Study",
            Some("https://doi.org/10.1/abc"),
            2020,
            9,
        );
        let d = deduplicate(vec![a, b]);
        assert_eq!(d.merged.len(), 1);
        assert_eq!(d.groups[0].len(), 2);
        assert_eq!(d.merged[0].citation_count, Some(9));
        assert!(d.merged[0].source_ids.iter().any(|(p, _)| p == "crossref"));
    }

    #[test]
    fn merges_near_titles_without_doi() {
        let a = rec(
            "openalex",
            "Analisis Kemiskinan di Aceh 2015-2020",
            None,
            2020,
            1,
        );
        let b = rec(
            "semantic_scholar",
            "Analisis kemiskinan di Aceh, 2015–2020!",
            None,
            2021,
            2,
        );
        let d = deduplicate(vec![a, b]);
        assert_eq!(d.merged.len(), 1, "expected weak-key merge");
    }

    #[test]
    fn keeps_distinct_records() {
        let a = rec("openalex", "Poverty in Aceh", None, 2020, 1);
        let b = rec(
            "openalex",
            "Sentiment analysis of tourism reviews",
            None,
            2019,
            1,
        );
        let d = deduplicate(vec![a, b]);
        assert_eq!(d.merged.len(), 2);
    }

    #[test]
    fn merges_by_isbn() {
        let mut a = Record::new("openlibrary", Kind::Book, "Buku Satu");
        a.isbn = vec!["9780306406157".into()];
        let mut b = Record::new("google_books", Kind::Book, "Buku Satu (edisi 2)");
        b.isbn = vec!["0-306-40615-2".into()];
        let d = deduplicate(vec![a, b]);
        assert_eq!(d.merged.len(), 1);
    }
}
