//! Record model shared by every provider, plus helpers for citation keys and
//! normalization used by deduplication.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Article,
    Book,
    Dataset,
    Thesis,
    Gov,
    Journal,
    Preprint,
    ConferencePaper,
    Software,
    PreprintServer,
    Other,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Article => "article",
            Kind::Book => "book",
            Kind::Dataset => "dataset",
            Kind::Thesis => "thesis",
            Kind::Gov => "gov",
            Kind::Journal => "journal",
            Kind::Preprint => "preprint",
            Kind::ConferencePaper => "conference_paper",
            Kind::Software => "software",
            Kind::PreprintServer => "preprint",
            Kind::Other => "other",
        }
    }
    pub fn label_id(self) -> &'static str {
        match self {
            Kind::Article => "Artikel",
            Kind::Book => "Buku",
            Kind::Dataset => "Dataset",
            Kind::Thesis => "Skripsi/Tesis",
            Kind::Gov => "Regulasi",
            Kind::Journal => "Jurnal",
            Kind::Preprint => "Preprint",
            Kind::ConferencePaper => "Prosiding",
            Kind::Software => "Perangkat lunak",
            Kind::PreprintServer => "Preprint",
            Kind::Other => "Lainnya",
        }
    }
    pub fn label_en(self) -> &'static str {
        match self {
            Kind::Article => "Article",
            Kind::Book => "Book",
            Kind::Dataset => "Dataset",
            Kind::Thesis => "Thesis",
            Kind::Gov => "Regulation",
            Kind::Journal => "Journal",
            Kind::Preprint => "Preprint",
            Kind::ConferencePaper => "Conference paper",
            Kind::Software => "Software",
            Kind::PreprintServer => "Preprint",
            Kind::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OaStatus {
    Gold,
    Green,
    Hybrid,
    Bronze,
    Diamond,
    Closed,
    Unknown,
}

impl OaStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            OaStatus::Gold => "gold",
            OaStatus::Green => "green",
            OaStatus::Hybrid => "hybrid",
            OaStatus::Bronze => "bronze",
            OaStatus::Diamond => "diamond",
            OaStatus::Closed => "closed",
            OaStatus::Unknown => "unknown",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "gold" => OaStatus::Gold,
            "green" => OaStatus::Green,
            "hybrid" => OaStatus::Hybrid,
            "bronze" => OaStatus::Bronze,
            "diamond" => OaStatus::Diamond,
            "closed" => OaStatus::Closed,
            _ => OaStatus::Unknown,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub name: String,
    pub orcid: Option<String>,
    pub affiliation: Option<String>,
    pub country: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OaLocation {
    pub url: String,
    pub version: Option<String>,
    pub license: Option<String>,
    pub host: Option<String>,
    pub is_pdf: bool,
}

/// One best-effort record from one provider. Missing fields stay `None`; nothing is guessed.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Record {
    pub id_internal: String,
    pub kind: Kind,
    pub title: String,
    pub title_alt: Option<String>,
    pub authors: Vec<Author>,
    pub year: Option<i32>,
    pub date: Option<String>,
    pub venue: Option<String>,
    pub doi: Option<String>,
    pub isbn: Vec<String>,
    pub issn: Vec<String>,
    pub urls: Vec<String>,
    pub abstract_: Option<String>,
    pub lang: Option<String>,
    pub subjects: Vec<String>,
    pub citation_count: Option<i64>,
    pub oa_status: OaStatus,
    pub oa_locations: Vec<OaLocation>,
    pub license: Option<String>,
    pub funders: Vec<String>,
    pub is_retracted: Option<bool>,
    pub retraction_info: Option<String>,
    pub source_ids: Vec<(String, String)>,
    /// Which provider supplied the record; keeps provenance for merged records.
    pub provenance: Vec<Provenance>,
    pub fetched_at: i64,
    pub extra_json: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    pub provider: String,
    pub external_id: String,
    pub fetched_at: i64,
}

impl Default for Kind {
    fn default() -> Self {
        Kind::Other
    }
}

impl Default for OaStatus {
    fn default() -> Self {
        OaStatus::Unknown
    }
}

impl Record {
    pub fn new(provider: &str, kind: Kind, title: impl Into<String>) -> Self {
        let fetched_at = cendekia_time_now();
        Record {
            kind,
            title: title.into(),
            provenance: vec![Provenance {
                provider: provider.to_string(),
                external_id: String::new(),
                fetched_at,
            }],
            fetched_at,
            ..Default::default()
        }
    }

    pub fn source_id(&self, provider: &str) -> Option<&str> {
        self.source_ids
            .iter()
            .find(|(p, _)| p == provider)
            .map(|(_, id)| id.as_str())
    }

    pub fn first_author_surname(&self) -> Option<String> {
        let name = self.authors.first()?.name.trim();
        if name.is_empty() {
            return None;
        }
        if let Some((_, last)) = name.rsplit_once(' ') {
            Some(last.trim_matches(',').to_string())
        } else {
            Some(name.to_string())
        }
    }

    /// Deterministic local primary key: sha256 of provider|external id when available,
    /// else of the normalized DOI, else of the normalized title+year.
    pub fn compute_id(&mut self) {
        if let Some((_, ext)) = self
            .provenance
            .first()
            .map(|p| (p.provider.clone(), p.external_id.clone()))
        {
            self.id_internal = format!("{}-{}", self.provenance[0].provider, sanitize_key(&ext));
            return;
        }
        if let Some(doi) = &self.doi {
            self.id_internal = format!("doi-{}", sanitize_key(doi));
        } else {
            self.id_internal = format!(
                "t-{}",
                short_hash(&format!(
                    "{}|{}",
                    crate::normalize::norm_title(&self.title),
                    self.year.unwrap_or(0)
                ))
            );
        }
    }

    pub fn year_or_zero(&self) -> i32 {
        self.year.unwrap_or(0)
    }

    pub fn has_oa(&self) -> bool {
        !self.oa_locations.is_empty()
            || matches!(
                self.oa_status,
                OaStatus::Gold
                    | OaStatus::Green
                    | OaStatus::Hybrid
                    | OaStatus::Bronze
                    | OaStatus::Diamond
            )
    }

    pub fn best_oa(&self) -> Option<&OaLocation> {
        fn rank(v: &str) -> u8 {
            match v.to_ascii_lowercase().as_str() {
                "published" | "publisher" | "vor" => 0,
                "accepted" | "am" | "postprint" => 1,
                "submitted" | "preprint" => 2,
                _ => 3,
            }
        }
        self.oa_locations
            .iter()
            .min_by_key(|l| (rank(l.version.as_deref().unwrap_or("")), !l.is_pdf))
    }
}

pub fn cendekia_time_now() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Lowercase, keep `[a-z0-9.-]`, replace others with `_`, truncate.
pub fn sanitize_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
            out.push(c.to_ascii_lowercase());
        } else if c == '/' || c == ':' || c == ' ' || c == '_' {
            out.push('_');
        }
    }
    out.truncate(96);
    out.trim_matches('_').to_string()
}

pub fn short_hash(s: &str) -> String {
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(s.as_bytes());
    d[..8].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_id_from_provider_and_external() {
        let mut r = Record::new("openalex", Kind::Article, "A");
        r.provenance[0].external_id = "https://openalex.org/W123".into();
        r.compute_id();
        assert_eq!(r.id_internal, "openalex-https___openalex.org_w123");
    }

    #[test]
    fn best_oa_prefers_published_pdf() {
        let mut r = Record::new("x", Kind::Article, "t");
        r.oa_locations = vec![
            OaLocation {
                url: "a".into(),
                version: Some("submitted".into()),
                ..Default::default()
            },
            OaLocation {
                url: "b".into(),
                version: Some("published".into()),
                is_pdf: true,
                ..Default::default()
            },
        ];
        assert_eq!(r.best_oa().unwrap().url, "b");
    }
}
