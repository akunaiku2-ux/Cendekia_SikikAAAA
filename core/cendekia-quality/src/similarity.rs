//! Local plagiarism-prevention checks (F42) and title novelty (F29).
//! Shingle containment + Jaccard + longest common substring, all deterministic.

use serde::{Deserialize, Serialize};
use strsim::jaro_winkler;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlapReport {
    pub shingle_size: usize,
    pub containment: f64,
    pub jaccard: f64,
    pub longest_common_words: usize,
    pub flagged_sentences: Vec<String>,
}

pub fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

fn shingles(ws: &[String], n: usize) -> std::collections::HashSet<String> {
    let mut set = std::collections::HashSet::new();
    if ws.len() < n {
        if !ws.is_empty() {
            set.insert(ws.join(" "));
        }
        return set;
    }
    for w in ws.windows(n) {
        set.insert(w.join(" "));
    }
    set
}

pub fn compare(source: &str, paraphrase: &str) -> OverlapReport {
    let a = words(source);
    let b = words(paraphrase);
    let n = 5;
    let sa = shingles(&a, n);
    let sb = shingles(&b, n);
    let inter = sa.intersection(&sb).count() as f64;
    let union = sa.union(&sb).count().max(1) as f64;
    let containment = if sb.is_empty() {
        0.0
    } else {
        inter / sb.len().max(1) as f64
    };
    let jaccard = inter / union;
    let lcs = longest_common_substring_words(&a, &b);
    let flagged = flagged_sentences(source, paraphrase, 0.6);
    OverlapReport {
        shingle_size: n,
        containment,
        jaccard,
        longest_common_words: lcs,
        flagged_sentences: flagged,
    }
}

fn longest_common_substring_words(a: &[String], b: &[String]) -> usize {
    let mut best = 0usize;
    let mut prev = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        let mut cur = vec![0usize; b.len() + 1];
        for j in 1..=b.len() {
            if a[i - 1] == b[j - 1] {
                cur[j] = prev[j - 1] + 1;
                best = best.max(cur[j]);
            }
        }
        prev = cur;
    }
    best
}

/// Sentences in the paraphrase that still share ≥ threshold of their 5-gram shingles.
pub fn flagged_sentences(source: &str, paraphrase: &str, threshold: f64) -> Vec<String> {
    let src_words = words(source);
    let src_shingles = shingles(&src_words, 5);
    let mut out = Vec::new();
    for sent in paraphrase.split(['.', '!', '?', '\n']) {
        let ws = words(sent);
        if ws.len() < 6 {
            continue;
        }
        let ss = shingles(&ws, 5);
        if ss.is_empty() {
            continue;
        }
        let inter = ss.intersection(&src_shingles).count() as f64 / ss.len() as f64;
        if inter >= threshold {
            out.push(sent.trim().to_string());
        }
    }
    out
}

/// F29 title novelty: similarity score against a list of candidate titles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimilarTitle {
    pub title: String,
    pub year: Option<i32>,
    pub campus: Option<String>,
    pub score: f64,
}

pub fn novelty(
    title: &str,
    candidates: &[(String, Option<i32>, Option<String>)],
    top: usize,
) -> Vec<SimilarTitle> {
    novelty_scored(title, candidates, top, 0.55)
}

/// Novelty search for a single user-typed title. Titles are short, so the similarity
/// threshold is lower than for full-text overlap (0.55 Jaro-Winkler on 60-char prefixes
/// catches "Pengaruh X terhadap Y" variants while ignoring unrelated topics).
pub fn novelty_scored(
    title: &str,
    candidates: &[(String, Option<i32>, Option<String>)],
    top: usize,
    threshold: f64,
) -> Vec<SimilarTitle> {
    let t = title.to_lowercase();
    let mut scored: Vec<SimilarTitle> = candidates
        .iter()
        .map(|(c, y, campus)| SimilarTitle {
            title: c.clone(),
            year: *y,
            campus: campus.clone(),
            score: jaro_winkler(&t, &c.to_lowercase()),
        })
        .filter(|s| s.score > threshold)
        .collect();
    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored.truncate(top);
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_text_is_fully_overlapping() {
        let s = "Kemiskinan di Aceh meningkat karena pertumbuhan ekonomi melambat pada tahun 2020";
        let r = compare(s, s);
        assert!(r.containment > 0.99);
        assert!(!r.flagged_sentences.is_empty());
    }

    #[test]
    fn genuine_paraphrase_is_flagged_less() {
        let src = "Penelitian ini bertujuan menganalisis pengaruh pertumbuhan ekonomi terhadap kemiskinan di Aceh";
        let par = "Studi ini mengukur dampak ekspansi ekonomi terhadap tingkat kemiskinan di Provinsi Aceh";
        let r = compare(src, par);
        assert!(r.containment < 0.5);
        assert!(r.longest_common_words < 6);
    }

    #[test]
    fn novelty_ranks_near_duplicates_first() {
        let cands = vec![
            (
                "Analisis Kemiskinan di Aceh 2020".to_string(),
                Some(2020),
                Some("USK".to_string()),
            ),
            (
                "Machine learning untuk klasifikasi citra".to_string(),
                Some(2019),
                None,
            ),
        ];
        let out = novelty("Analisis Kemiskinan di Aceh", &cands, 5);
        assert_eq!(out[0].title, "Analisis Kemiskinan di Aceh 2020");
    }
}
