//! Source-quality instruments: honest indicators, never verdicts.

pub mod audit;
pub mod grim;
pub mod journal;
pub mod similarity;
pub mod statcheck;

use serde::{Deserialize, Serialize};

/// Credibility badge set for F14 (no single misleading score).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Badges {
    pub in_doaj: Option<bool>,
    pub sinta_level: Option<u8>,
    pub citation_count: Option<i64>,
    pub oa: bool,
    pub kind: String,
    pub peer_review_detected: Option<bool>,
    pub is_retracted: Option<bool>,
    pub is_preprint: bool,
}

/// F13 banner severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetractionSeverity {
    Retracted,
    Concern,
    Corrected,
    None,
}

pub fn severity_from_update_kinds(kinds: &[String]) -> RetractionSeverity {
    let mut sev = RetractionSeverity::None;
    for k in kinds {
        match k.to_ascii_lowercase().as_str() {
            "retraction" => return RetractionSeverity::Retracted,
            "expression_of_concern" | "concern" => sev = RetractionSeverity::Concern,
            "correction" | "erratum" => {
                if sev == RetractionSeverity::None {
                    sev = RetractionSeverity::Corrected
                }
            }
            _ => {}
        }
    }
    sev
}

/// F16: which library items / notes / chapters cite a retracted item.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DominoImpact {
    pub retracted_title: String,
    pub citing_items: Vec<String>,
    pub affected_notes: Vec<i64>,
    pub affected_chapters: Vec<i64>,
    pub affected_matrix_rows: Vec<i64>,
}

/// F19: citation diversity audit numbers (neutral presentation).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiversityReport {
    pub total: usize,
    pub by_country: Vec<(String, usize)>,
    pub global_north: usize,
    pub global_south: usize,
    pub by_language: Vec<(String, usize)>,
    pub by_decade: Vec<(i32, usize)>,
    pub oa_share: f64,
    pub indonesian_authors_share: f64,
    pub unknown_country: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retraction_beats_correction() {
        let s = severity_from_update_kinds(&["correction".into(), "retraction".into()]);
        assert_eq!(s, RetractionSeverity::Retracted);
        assert_eq!(
            severity_from_update_kinds(&["expression_of_concern".into()]),
            RetractionSeverity::Concern
        );
    }
}
