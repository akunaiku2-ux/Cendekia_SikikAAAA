//! F19 citation-diversity audit and F41 bibliography fitness, computed from records.

use serde::{Deserialize, Serialize};

use cendekia_sources::model::Record;

use crate::DiversityReport;

/// ISO3/No: countries treated as Global North for the audit's neutral grouping.
const GLOBAL_NORTH: &[&str] = &[
    "USA", "CAN", "GBR", "DEU", "FRA", "ITA", "ESP", "NLD", "BEL", "CHE", "AUT", "SWE", "NOR",
    "DNK", "FIN", "IRL", "JPN", "KOR", "AUS", "NZL", "ISR", "SGP", "HKG", "CZE", "POL", "PRT",
    "GRC", "EST", "LVA", "LTU", "SVN", "SVK", "HUN", "HRV", "LUX", "ISL", "MLT", "CYP", "TWN",
    "SAU", "ARE", "QAT", "KWT", "BHR", "OMN",
];

pub fn audit(records: &[Record]) -> DiversityReport {
    let mut by_country: std::collections::HashMap<String, usize> = Default::default();
    let mut by_lang: std::collections::HashMap<String, usize> = Default::default();
    let mut by_decade: std::collections::HashMap<i32, usize> = Default::default();
    let mut unknown = 0usize;
    let mut north = 0usize;
    let mut south = 0usize;
    let mut oa = 0usize;
    let mut indonesian_first = 0usize;
    for r in records {
        let mut countries: Vec<&str> = r
            .authors
            .iter()
            .filter_map(|a| a.country.as_deref())
            .collect();
        if countries.is_empty() {
            unknown += 1;
        }
        for c in &countries {
            *by_country.entry(c.to_string()).or_default() += 1;
            if GLOBAL_NORTH.contains(c) {
                north += 1;
            } else {
                south += 1;
            }
        }
        let _ = &mut countries;
        if let Some(l) = &r.lang {
            *by_lang.entry(l.clone()).or_default() += 1;
        }
        if let Some(y) = r.year {
            *by_decade.entry((y / 10) * 10).or_default() += 1;
        }
        if r.has_oa() {
            oa += 1;
        }
        if r.authors.iter().any(|a| a.country.as_deref() == Some("ID")) {
            indonesian_first += 1;
        }
    }
    let total = records.len().max(1);
    let mut by_country: Vec<(String, usize)> = by_country.into_iter().collect();
    by_country.sort_by_key(|b| std::cmp::Reverse(b.1));
    let mut by_lang: Vec<(String, usize)> = by_lang.into_iter().collect();
    by_lang.sort_by_key(|b| std::cmp::Reverse(b.1));
    let mut by_decade: Vec<(i32, usize)> = by_decade.into_iter().collect();
    by_decade.sort_by_key(|(d, _)| *d);
    DiversityReport {
        total: records.len(),
        by_country,
        global_north: north,
        global_south: south,
        by_language: by_lang,
        by_decade,
        oa_share: oa as f64 / total as f64,
        indonesian_authors_share: indonesian_first as f64 / total as f64,
        unknown_country: unknown,
    }
}

/// F41 bibliography fitness summary.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FitnessReport {
    pub count: usize,
    pub median_age: f64,
    pub share_last_5: f64,
    pub share_last_10: f64,
    pub journals: usize,
    pub books: usize,
    pub other: usize,
    pub oa_share: f64,
}

pub fn bibliography_fitness(records: &[Record], current_year: i32) -> FitnessReport {
    let ages: Vec<f64> = records
        .iter()
        .filter_map(|r| r.year.map(|y| (current_year - y) as f64))
        .filter(|a| *a >= -1.0)
        .collect();
    let mut sorted = ages.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = if sorted.is_empty() {
        0.0
    } else if sorted.len() % 2 == 0 {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    } else {
        sorted[sorted.len() / 2]
    };
    let total = records.len().max(1) as f64;
    let share_5 = ages.iter().filter(|a| **a <= 5.0).count() as f64 / total;
    let share_10 = ages.iter().filter(|a| **a <= 10.0).count() as f64 / total;
    let journals = records
        .iter()
        .filter(|r| {
            matches!(
                r.kind,
                cendekia_sources::model::Kind::Article | cendekia_sources::model::Kind::Preprint
            )
        })
        .count();
    let books = records
        .iter()
        .filter(|r| r.kind == cendekia_sources::model::Kind::Book)
        .count();
    let oa = records.iter().filter(|r| r.has_oa()).count();
    FitnessReport {
        count: records.len(),
        median_age: median,
        share_last_5: share_5,
        share_last_10: share_10,
        journals,
        books,
        other: records.len().saturating_sub(journals + books),
        oa_share: oa as f64 / total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cendekia_sources::model::{Author, Kind, OaLocation};

    fn rec(year: i32, country: &str, oa: bool) -> Record {
        let mut r = Record::new("x", Kind::Article, "t");
        r.year = Some(year);
        r.authors = vec![Author {
            name: "A".into(),
            country: Some(country.into()),
            ..Default::default()
        }];
        if oa {
            r.oa_locations.push(OaLocation {
                url: "u".into(),
                ..Default::default()
            });
        }
        r
    }

    #[test]
    fn audit_counts_north_south() {
        let recs = vec![
            rec(2020, "ID", true),
            rec(2019, "USA", false),
            rec(2021, "ID", false),
            rec(2010, "GBR", true),
        ];
        let a = audit(&recs);
        assert_eq!(a.global_north, 2);
        assert_eq!(a.global_south, 2);
        assert!((a.oa_share - 0.5).abs() < 0.01);
        assert!((a.indonesian_authors_share - 0.5).abs() < 0.01);
    }

    #[test]
    fn fitness_median_and_shares() {
        let recs = vec![
            rec(2024, "ID", true),
            rec(2014, "ID", false),
            rec(2019, "ID", true),
        ];
        let f = bibliography_fitness(&recs, 2026);
        assert_eq!(f.count, 3);
        assert_eq!(f.median_age, 7.0);
        assert!((f.share_last_5 - 1.0 / 3.0).abs() < 0.01);
    }
}
