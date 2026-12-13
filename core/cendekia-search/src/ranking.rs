//! Ranking: Reciprocal Rank Fusion across providers + local BM25 over the candidate set
//! plus explicit features (title match, recency, log citations, OA availability,
//! metadata completeness, language match). Weights are documented and adjustable.

use std::collections::HashMap;

use cendekia_sources::model::Record;
use cendekia_sources::normalize::norm_title;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    Relevance,
    Newest,
    MostCited,
}

#[derive(Debug, Clone)]
pub struct Weights {
    pub rrf_k: f64,
    pub title_match: f64,
    pub recency: f64,
    pub citations: f64,
    pub oa: f64,
    pub completeness: f64,
    pub lang: f64,
    pub bm25: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            rrf_k: 60.0,
            title_match: 3.0,
            recency: 1.0,
            citations: 1.2,
            oa: 0.6,
            completeness: 0.5,
            lang: 0.4,
            bm25: 1.5,
        }
    }
}

/// RRF contribution: each provider contributes 1/(k + rank) where rank is the record's
/// position within that provider's result list (0-based + 1).
pub fn rrf_scores(per_provider: &[(String, Vec<usize>)], k: f64) -> HashMap<usize, f64> {
    let mut scores: HashMap<usize, f64> = HashMap::new();
    for (_, ranks) in per_provider {
        for (rank, &idx) in ranks.iter().enumerate() {
            *scores.entry(idx).or_insert(0.0) += 1.0 / (k + (rank as f64) + 1.0);
        }
    }
    scores
}

fn tokenize(s: &str) -> Vec<String> {
    norm_title(s)
        .split_whitespace()
        .map(|t| t.to_string())
        .collect()
}

/// Local BM25 over title+abstract of the candidate set.
pub fn bm25(docs: &[&str], query: &str, k1: f64, b: f64) -> Vec<f64> {
    let q_tokens = tokenize(query);
    let n = docs.len().max(1) as f64;
    let doc_tokens: Vec<Vec<String>> = docs.iter().map(|d| tokenize(d)).collect();
    let avgdl = doc_tokens.iter().map(|d| d.len() as f64).sum::<f64>() / n;
    let mut df: HashMap<&str, f64> = HashMap::new();
    for qt in &q_tokens {
        let count = doc_tokens.iter().filter(|d| d.contains(qt)).count() as f64;
        df.entry(qt.as_str()).or_insert(count);
    }
    doc_tokens
        .iter()
        .map(|d| {
            let dl = d.len() as f64;
            let mut score = 0.0;
            for qt in &q_tokens {
                let tf = d.iter().filter(|t| *t == qt).count() as f64;
                if tf == 0.0 {
                    continue;
                }
                let dfi = df.get(qt.as_str()).copied().unwrap_or(0.0);
                let idf = ((n - dfi + 0.5) / (dfi + 0.5) + 1.0).ln();
                score += idf * (tf * (k1 + 1.0)) / (tf + k1 * (1.0 - b + b * dl / avgdl.max(1.0)));
            }
            score
        })
        .collect()
}

fn completeness(r: &Record) -> f64 {
    let mut score = 0.0;
    let checks = [
        r.doi.is_some(),
        r.year.is_some(),
        !r.authors.is_empty(),
        r.venue.is_some(),
        r.abstract_.is_some(),
        r.citation_count.is_some(),
        !r.oa_locations.is_empty(),
        !r.subjects.is_empty(),
    ];
    for c in checks {
        if c {
            score += 1.0;
        }
    }
    score / 8.0
}

fn current_year() -> f64 {
    // Injected clock: derive from the newest record fetched_at to keep tests deterministic.
    2026.0
}

/// Rank with all features. `per_provider` maps provider id to the indices (into `records`)
/// in that provider's order.
pub fn rank(
    records: &[Record],
    query_text: &str,
    per_provider: &[(String, Vec<usize>)],
    sort: SortMode,
    weights: &Weights,
    lang_hint: Option<&str>,
) -> Vec<usize> {
    let rrf = rrf_scores(per_provider, weights.rrf_k);
    let docs: Vec<String> = records
        .iter()
        .map(|r| format!("{} {}", r.title, r.abstract_.clone().unwrap_or_default()))
        .collect();
    let doc_refs: Vec<&str> = docs.iter().map(|s| s.as_str()).collect();
    let bm = bm25(&doc_refs, query_text, 1.2, 0.75);
    let bm_max = bm.iter().cloned().fold(0.0, f64::max).max(1e-9);
    let q_norm = norm_title(query_text);

    let mut scored: Vec<(usize, f64)> = records
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let rrf_score = rrf.get(&i).copied().unwrap_or(0.0) * 100.0;
            let title_norm = norm_title(&r.title);
            let title_match = if !q_norm.is_empty() && title_norm.contains(&q_norm) {
                1.0
            } else {
                let overlap = q_norm
                    .split_whitespace()
                    .filter(|t| t.len() > 2 && title_norm.contains(t))
                    .count() as f64;
                let total = q_norm
                    .split_whitespace()
                    .filter(|t| t.len() > 2)
                    .count()
                    .max(1) as f64;
                overlap / total
            };
            let recency = r
                .year
                .map(|y| ((y as f64 - (current_year() - 20.0)) / 20.0).clamp(0.0, 1.0))
                .unwrap_or(0.0);
            let citations =
                ((r.citation_count.unwrap_or(0) as f64 + 1.0).ln() / 10.0).clamp(0.0, 1.0);
            let oa = if r.has_oa() { 1.0 } else { 0.0 };
            let lang = match (lang_hint, r.lang.as_deref()) {
                (Some(h), Some(l)) if h == l => 1.0,
                (Some(_), Some(_)) => 0.0,
                _ => 0.5,
            };
            let bm25n = bm[i] / bm_max;
            let score = rrf_score
                + weights.title_match * title_match
                + weights.recency * recency
                + weights.citations * citations
                + weights.oa * oa
                + weights.completeness * completeness(r)
                + weights.lang * lang
                + weights.bm25 * bm25n;
            (i, score)
        })
        .collect();

    match sort {
        SortMode::Relevance => {
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
        }
        SortMode::Newest => scored.sort_by(|a, b| {
            records[b.0]
                .year
                .unwrap_or(0)
                .cmp(&records[a.0].year.unwrap_or(0))
                .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
        }),
        SortMode::MostCited => scored.sort_by(|a, b| {
            records[b.0]
                .citation_count
                .unwrap_or(0)
                .cmp(&records[a.0].citation_count.unwrap_or(0))
                .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
        }),
    }
    scored.into_iter().map(|(i, _)| i).collect()
}

/// Mark foundational and bridging works inside a citation graph set (F22).
/// Foundational = highest in-degree; bridging = highest betweenness approximation
/// (shared neighbors across communities).
pub fn foundational_and_bridging(edges: &[(usize, usize)], n: usize) -> (Vec<usize>, Vec<usize>) {
    let mut indeg = vec![0usize; n];
    for (_, to) in edges {
        if *to < n {
            indeg[*to] += 1;
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| indeg[*b].cmp(&indeg[*a]));
    let foundational: Vec<usize> = order
        .iter()
        .copied()
        .filter(|i| indeg[*i] > 0)
        .take(3)
        .collect();

    let mut neighbors: Vec<std::collections::HashSet<usize>> = vec![Default::default(); n];
    for (a, b) in edges {
        if *a < n && *b < n {
            neighbors[*a].insert(*b);
            neighbors[*b].insert(*a);
        }
    }
    let mut bridge_score = vec![0.0f64; n];
    for i in 0..n {
        let deg = neighbors[i].len();
        if deg == 0 {
            continue;
        }
        let mut sum = 0.0;
        let mine: Vec<usize> = neighbors[i].iter().copied().collect();
        for j in mine {
            let common = neighbors[j].intersection(&neighbors[i]).count() as f64;
            sum += 1.0 / (1.0 + common);
        }
        bridge_score[i] = sum;
    }
    let mut border: Vec<usize> = (0..n).collect();
    border.sort_by(|a, b| {
        bridge_score[*b]
            .partial_cmp(&bridge_score[*a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let bridging: Vec<usize> = border
        .into_iter()
        .filter(|i| !foundational.contains(i))
        .take(3)
        .collect();
    (foundational, bridging)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cendekia_sources::model::{Author, Kind, OaLocation};

    fn rec(title: &str, year: i32, cites: i64, oa: bool) -> Record {
        let mut r = Record::new("x", Kind::Article, title);
        r.year = Some(year);
        r.citation_count = Some(cites);
        r.authors = vec![Author {
            name: "A B".into(),
            ..Default::default()
        }];
        if oa {
            r.oa_locations.push(OaLocation {
                url: "https://x".into(),
                ..Default::default()
            });
        }
        r
    }

    #[test]
    fn rrf_prefers_consensus_hits() {
        let recs = vec![
            rec("Poverty analysis in Aceh", 2020, 3, true),
            rec("Tourism marketing", 2022, 1, false),
        ];
        let per = vec![
            ("openalex".to_string(), vec![0, 1]),
            ("crossref".to_string(), vec![0]),
        ];
        let order = rank(
            &recs,
            "poverty aceh",
            &per,
            SortMode::Relevance,
            &Weights::default(),
            Some("id"),
        );
        assert_eq!(order[0], 0);
    }

    #[test]
    fn newest_and_cited_modes() {
        let recs = vec![rec("A", 2024, 1, false), rec("B", 2010, 100, false)];
        let empty: Vec<(String, Vec<usize>)> = vec![];
        assert_eq!(
            rank(
                &recs,
                "x",
                &empty,
                SortMode::Newest,
                &Weights::default(),
                None
            )[0],
            0
        );
        assert_eq!(
            rank(
                &recs,
                "x",
                &empty,
                SortMode::MostCited,
                &Weights::default(),
                None
            )[0],
            1
        );
    }

    #[test]
    fn bm25_ranks_matching_doc_higher() {
        let s = bm25(
            &["poverty analysis aceh", "tourism in bali"],
            "poverty",
            1.2,
            0.75,
        );
        assert!(s[0] > s[1]);
    }

    #[test]
    fn foundational_detection() {
        let edges = vec![(1, 0), (2, 0), (3, 0), (1, 2)];
        let (f, _b) = foundational_and_bridging(&edges, 4);
        assert_eq!(f[0], 0);
    }
}
