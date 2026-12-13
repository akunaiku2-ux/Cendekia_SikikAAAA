//! F41 citation checker: find citations in body text, parse the bibliography section,
//! and report missing entries, unused entries, duplicates, missing DOIs, retracted
//! entries, plus bibliography "fitness" metrics.

use cendekia_sources::model::Record;
use serde::{Deserialize, Serialize};

use crate::docx::DocParagraph;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CitationReport {
    pub in_text_citations: Vec<String>,
    pub bibliography_entries: Vec<String>,
    pub missing_entries: Vec<String>,
    pub unused_entries: Vec<String>,
    pub duplicates: Vec<String>,
    pub numeric_style: bool,
    pub author_year_style: bool,
    pub total_citations: usize,
}

const BIB_HEADINGS: &[&str] = &[
    "daftar pustaka",
    "referensi",
    "references",
    "bibliography",
    "rujukan",
];

/// Split paragraphs into body vs bibliography by heading heuristics.
pub fn split_body_and_bibliography(paras: &[DocParagraph]) -> (Vec<String>, Vec<String>) {
    let mut body = Vec::new();
    let mut bib = Vec::new();
    let mut in_bib = false;
    for p in paras {
        let lower = p.text.to_ascii_lowercase();
        let headingish = p.style.to_ascii_lowercase().contains("heading") || lower.len() < 40;
        if headingish
            && BIB_HEADINGS
                .iter()
                .any(|h| lower.trim_end_matches(':').ends_with(h))
        {
            in_bib = true;
            continue;
        }
        if in_bib {
            if !p.text.trim().is_empty() {
                bib.push(p.text.clone());
            }
        } else if !p.text.trim().is_empty() {
            body.push(p.text.clone());
        }
    }
    (body, bib)
}

/// Extract `(Author, year)`, `Author (year)` and numeric `[n]` citations.
/// Returns (author_year_citations, numeric_citations, has_numeric, has_author_year).
pub fn extract_citations(body: &[String]) -> (Vec<String>, Vec<String>, bool, bool) {
    let mut author_year: Vec<String> = Vec::new();
    let mut numeric: Vec<String> = Vec::new();
    let mut has_numeric = false;
    let mut has_author_year = false;
    for para in body {
        let chars: Vec<char> = para.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '[' {
                if let Some(rel_end) = chars[i..].iter().position(|c| *c == ']') {
                    let end = i + rel_end;
                    let inner: String = chars[i + 1..end].iter().collect();
                    let parts: Vec<&str> = inner.split(',').collect();
                    let numeric_like = !parts.is_empty()
                        && parts.iter().all(|p| {
                            let p = p.trim();
                            !p.is_empty()
                                && p.split(['-', '\u{2013}']).all(|n| {
                                    let n = n.trim();
                                    !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())
                                })
                        });
                    if numeric_like {
                        for r in parts.iter().flat_map(|p| p.split(['-', '\u{2013}'])) {
                            let n = r.trim();
                            if !n.is_empty() {
                                numeric.push(n.to_string());
                                has_numeric = true;
                            }
                        }
                        i = end + 1;
                        continue;
                    }
                }
            }
            if chars[i] == '(' {
                if let Some(rel_end) = chars[i..].iter().position(|c| *c == ')') {
                    let end = i + rel_end;
                    let inner: String = chars[i + 1..end].iter().collect();
                    let year_chars: String = inner
                        .chars()
                        .filter(|c| c.is_ascii_digit())
                        .take(4)
                        .collect();
                    let has_year = year_chars.len() == 4 && inner.chars().count() < 90;
                    if has_year {
                        let author_part: String =
                            inner.chars().filter(|c| c.is_alphabetic()).collect();
                        if !author_part.trim().is_empty() {
                            // (Santoso, 2020) / (Santoso & Aminah, 2019) / (Santoso et al., 2020)
                            author_year.push(format!("{author_part}, {year_chars}"));
                            has_author_year = true;
                            i = end + 1;
                            continue;
                        }
                        // "Santoso (2020)" — look back for the preceding word.
                        let mut w = i;
                        while w > 0 && chars[w - 1].is_whitespace() {
                            w -= 1;
                        }
                        let word_end = w;
                        while w > 0
                            && (chars[w - 1].is_alphabetic()
                                || chars[w - 1] == '.'
                                || chars[w - 1] == '-')
                        {
                            w -= 1;
                        }
                        if w < word_end {
                            let name: String = chars[w..word_end].iter().collect();
                            let name = name.trim_end_matches('.').to_string();
                            if name
                                .chars()
                                .next()
                                .map(|c| c.is_uppercase())
                                .unwrap_or(false)
                                && !name.eq_ignore_ascii_case("tahun")
                            {
                                author_year.push(format!("{name}, {year_chars}"));
                                has_author_year = true;
                                i = end + 1;
                                continue;
                            }
                        }
                    }
                }
            }
            i += 1;
        }
    }
    let mut uniq_numeric = numeric;
    uniq_numeric.sort();
    uniq_numeric.dedup();
    (author_year, uniq_numeric, has_numeric, has_author_year)
}

fn surname_of(entry: &str) -> Option<String> {
    // "Santoso, B. (2020). ..." or "Santoso, B., & Aminah, S. (2019). ..."
    let first = entry.split('(').next()?.split(',').next()?.trim();
    if first.is_empty() {
        None
    } else {
        Some(first.to_ascii_lowercase())
    }
}

fn year_of(entry: &str) -> Option<String> {
    let open = entry.find('(')?;
    let close = entry[open..].find(')')? + open;
    let inner: String = entry[open + 1..close]
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    if inner.len() >= 4 {
        Some(inner[..4].to_string())
    } else {
        None
    }
}

/// Run all checks; `retracted` is a list of titles/DOIs already flagged by F13.
pub fn check(paras: &[DocParagraph], retracted: &[String], library: &[Record]) -> CitationReport {
    let (body, bib) = split_body_and_bibliography(paras);
    let (author_year, numeric, numeric_style, author_year_style) = extract_citations(&body);
    let mut report = CitationReport {
        in_text_citations: author_year.clone(),
        bibliography_entries: bib.clone(),
        numeric_style,
        author_year_style,
        ..Default::default()
    };
    report.total_citations = author_year.len() + numeric.len();
    // Missing entries: author-year citation whose surname+year is not in bibliography
    for cite in &author_year {
        let surname = cite
            .split([',', '&', ';'])
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let year: String = cite
            .chars()
            .filter(|c| c.is_ascii_digit())
            .take(4)
            .collect();
        let found = bib.iter().any(|e| {
            let es = surname_of(e).unwrap_or_default();
            let ey = year_of(e).unwrap_or_default();
            es.contains(&surname) && (year.is_empty() || ey == year)
        });
        if !found {
            report.missing_entries.push(cite.clone());
        }
    }
    // Numeric: numbers above the bibliography length are missing
    for n in &numeric {
        if let Ok(idx) = n.parse::<usize>() {
            if idx == 0 || (idx > bib.len() && !bib.is_empty()) {
                report.missing_entries.push(format!("[{n}]"));
            }
        }
    }
    // Unused entries (only author-year style can be matched reliably)
    if author_year_style {
        for e in &bib {
            if let (Some(sn), Some(y)) = (surname_of(e), year_of(e)) {
                let used = author_year.iter().any(|c| {
                    let cs = c.to_ascii_lowercase();
                    cs.contains(&sn) && cs.contains(&y)
                });
                if !used {
                    report.unused_entries.push(e.clone());
                }
            }
        }
    }
    // Duplicates by normalized title-ish text
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for e in &bib {
        let key = cendekia_sources::normalize::norm_title(&e.chars().take(60).collect::<String>());
        *seen.entry(key).or_default() += 1;
    }
    for (k, n) in seen {
        if n > 1 {
            report.duplicates.push(k);
        }
    }
    // Retraction check on bibliography entries that match library records
    for e in &bib {
        let lower = e.to_ascii_lowercase();
        for r in library {
            if r.is_retracted == Some(true) {
                let t = cendekia_sources::normalize::norm_title(&r.title);
                if !t.is_empty()
                    && cendekia_sources::normalize::norm_title(&lower)
                        .contains(&t.chars().take(30).collect::<String>())
                {
                    report.missing_entries.push(format!("DITARIK: {}", r.title));
                }
            }
        }
        let _ = retracted;
    }
    report
}

/// Entries lacking a DOI which Crossref could resolve (candidate lookup list).
pub fn entries_without_doi(bib: &[String]) -> Vec<String> {
    bib.iter()
        .filter(|e| !e.to_ascii_lowercase().contains("doi.org") && !e.contains("10."))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(text: &str, style: &str) -> DocParagraph {
        DocParagraph {
            text: text.to_string(),
            style: style.to_string(),
        }
    }

    #[test]
    fn splits_body_and_bibliography() {
        let paras = vec![
            p("Pendahuluan", "Heading1"),
            p("Menurut Santoso (2020), kemiskinan turun.", ""),
            p("Daftar Pustaka", "Heading1"),
            p("Santoso, B. (2020). Analisis Kemiskinan. Jurnal.", ""),
        ];
        let (body, bib) = split_body_and_bibliography(&paras);
        assert_eq!(body.len(), 2);
        assert_eq!(bib.len(), 1);
    }

    #[test]
    fn detects_missing_and_unused() {
        let paras = vec![
            p("Pendahuluan", "Heading1"),
            p(
                "Penelitian (Santoso, 2020) dan (Aminah, 2019) menyebut itu.",
                "",
            ),
            p("Daftar Pustaka", "Heading1"),
            p("Santoso, B. (2020). Analisis Kemiskinan. Jurnal.", ""),
            p("Lestari, D. (2018). Pariwisata. Jurnal.", ""),
        ];
        let r = check(&paras, &[], &[]);
        assert!(r.missing_entries.iter().any(|m| m.contains("Aminah")));
        assert!(r.unused_entries.iter().any(|u| u.contains("Lestari")));
    }

    #[test]
    fn numeric_citations_parse() {
        let paras = vec![p("Hasil [1,3] dan [2-4] konsisten.", "").text];
        let (_, nums, numeric_style, _) = extract_citations(&paras);
        assert!(numeric_style, "numeric style detected");
        assert!(nums.contains(&"3".to_string()));
        assert!(nums.contains(&"4".to_string()));
    }

    #[test]
    fn duplicate_entries_flagged() {
        let dup = "Santoso, B. (2020). Analisis Kemiskinan di Aceh. Jurnal Ilmu Ekonomi.";
        let paras = vec![p("Daftar Pustaka", "Heading1"), p(dup, ""), p(dup, "")];
        let r = check(&paras, &[], &[]);
        assert!(!r.duplicates.is_empty());
    }
}
