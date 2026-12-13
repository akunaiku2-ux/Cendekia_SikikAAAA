//! F15 journal checker: indicators only, never a verdict.
//! Combine Crossref/DOAJ/ISSN facts; each indicator carries its own source.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Indicator {
    pub id: String,
    pub status: IndicatorStatus,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IndicatorStatus {
    Positive,
    Negative,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalReport {
    pub query: String,
    pub issn_valid: Option<bool>,
    pub indicators: Vec<Indicator>,
    pub checklist_url: String,
}

pub fn analyze(
    query: &str,
    is_issn: bool,
    doaj_found: bool,
    crossref_found: bool,
    publisher: Option<&str>,
    article_count: Option<i64>,
) -> JournalReport {
    let mut indicators = Vec::new();
    let issn_valid = if is_issn {
        Some(cendekia_sources::normalize::issn_valid(query))
    } else {
        None
    };
    if let Some(v) = issn_valid {
        indicators.push(Indicator {
            id: "issn_checksum".into(),
            status: if v {
                IndicatorStatus::Positive
            } else {
                IndicatorStatus::Negative
            },
            detail: Some(if v {
                "Digit pemeriksa ISSN valid.".into()
            } else {
                "Digit pemeriksa ISSN tidak valid.".into()
            }),
        });
    }
    indicators.push(Indicator {
        id: "doaj".into(),
        status: if doaj_found {
            IndicatorStatus::Positive
        } else {
            IndicatorStatus::Negative
        },
        detail: Some(if doaj_found {
            "Terdaftar di DOAJ.".into()
        } else {
            "Tidak ditemukan di DOAJ.".into()
        }),
    });
    indicators.push(Indicator {
        id: "crossref_member".into(),
        status: if crossref_found {
            IndicatorStatus::Positive
        } else {
            IndicatorStatus::Unknown
        },
        detail: Some(match (crossref_found, publisher) {
            (true, Some(p)) => format!("Penerbit terdeteksi di Crossref: {p}."),
            (true, None) => "Metadata ditemukan di Crossref.".into(),
            _ => "Tidak ditemukan metadata Crossref untuk kueri ini.".into(),
        }),
    });
    if let Some(n) = article_count {
        indicators.push(Indicator {
            id: "article_growth".into(),
            status: if n > 20_000 { IndicatorStatus::Negative } else { IndicatorStatus::Unknown },
            detail: Some(format!("Jumlah karya tercatat di OpenAlex: {n}. Jumlah sangat besar dalam waktu singkat perlu diperiksa manual.")),
        });
    }
    JournalReport {
        query: query.to_string(),
        issn_valid,
        indicators,
        checklist_url: "https://thinkchecksubmit.org/".into(),
    }
}

/// F14 SINTA badge from the optional static dataset (empty when no licensed source).
pub fn sinta_level(issn: &str, table: &[(String, u8)]) -> Option<u8> {
    table.iter().find(|(i, _)| i == issn).map(|(_, l)| *l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_is_neutral() {
        let r = analyze("1234-5678", true, false, false, None, None);
        assert!(r
            .indicators
            .iter()
            .any(|i| i.id == "doaj" && i.status == IndicatorStatus::Negative));
        assert!(r.checklist_url.contains("thinkchecksubmit"));
    }

    #[test]
    fn invalid_issn_flagged() {
        let r = analyze("1234-5679", true, false, false, None, None);
        assert_eq!(r.issn_valid, Some(false));
    }
}
