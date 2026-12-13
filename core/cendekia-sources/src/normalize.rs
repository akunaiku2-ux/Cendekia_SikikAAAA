//! Text normalization utilities: identifiers, titles, names, language detection.
//! One implementation per concept; duplicated normalization is a lint-level defect.

use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

pub fn nfkc(s: &str) -> String {
    s.nfkc().collect()
}

/// Normalize a DOI: lowercase, strip URL prefixes, strip trailing punctuation.
pub fn norm_doi(raw: &str) -> Option<String> {
    let mut s = raw.trim().to_ascii_lowercase();
    for p in [
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "doi:",
        "doi ",
        "https://www.doi.org/",
    ] {
        if let Some(rest) = s.strip_prefix(p) {
            s = rest.trim().to_string();
            break;
        }
    }
    let s: String = s.trim_end_matches(['.', ',', ';', ')', ']']).to_string();
    if s.starts_with("10.") && s.contains('/') && s.len() > 5 {
        Some(s)
    } else {
        None
    }
}

/// Normalize an ISBN-10/13 to ISBN-13 digits when the checksum is valid.
pub fn norm_isbn(raw: &str) -> Option<String> {
    let digits: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'x' || *c == 'X')
        .collect();
    match digits.len() {
        13 if isbn13_valid(&digits) => Some(digits),
        10 if isbn10_valid(&digits) => {
            let core = &digits[..9];
            let body = format!("978{core}");
            let check = isbn13_check_digit(&body);
            Some(format!("{body}{check}"))
        }
        _ => None,
    }
}

pub fn isbn13_check_digit(body12: &str) -> char {
    let sum: u32 = body12
        .chars()
        .filter_map(|c| c.to_digit(10))
        .enumerate()
        .map(|(i, d)| if i % 2 == 0 { d } else { d * 3 })
        .sum();
    char::from_digit((10 - (sum % 10)) % 10, 10).unwrap_or('0')
}

pub fn isbn13_valid(s: &str) -> bool {
    if s.len() != 13 || !s.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    isbn13_check_digit(&s[..12]) == s.chars().nth(12).unwrap_or('x')
}

pub fn isbn10_valid(s: &str) -> bool {
    if s.len() != 10 {
        return false;
    }
    let mut sum = 0u32;
    for (i, c) in s.chars().enumerate() {
        let v = if c == 'x' || c == 'X' {
            10
        } else if let Some(d) = c.to_digit(10) {
            d
        } else {
            return false;
        };
        sum += v * (10 - i as u32);
    }
    sum % 11 == 0
}

/// ISSN validation (mod-11 with weights 8..2) used by F15.
pub fn issn_valid(raw: &str) -> bool {
    let s: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase();
    if s.len() != 8 {
        return false;
    }
    let mut sum = 0u32;
    for (i, c) in s.chars().enumerate() {
        let v = if c == 'X' {
            10
        } else if let Some(d) = c.to_digit(10) {
            d
        } else {
            return false;
        };
        sum += v * (8 - i as u32);
    }
    sum % 11 == 0
}

/// Title normalization for dedup/BM25: NFKD, strip combining marks, lowercase,
/// collapse punctuation and whitespace, drop a small stopword set.
pub fn norm_title(t: &str) -> String {
    let decomposed: String = t.nfkd().collect();
    let mut out = String::with_capacity(decomposed.len());
    for c in decomposed.chars() {
        if is_combining_mark(c) {
            continue;
        }
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if c.is_whitespace() || c == '-' || c == '_' || c == ':' || c == ',' {
            out.push(' ');
        }
    }
    const STOP: &[&str] = &[
        "the", "a", "an", "of", "and", "dan", "yang", "di", "for", "in", "on", "to", "with", "pada",
    ];
    out.split_whitespace()
        .filter(|w| !STOP.contains(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Author surname normalization: NFKD, lowercase, strip titles like "dr", "prof".
pub fn norm_name(name: &str) -> String {
    let decomposed: String = name.nfkd().collect();
    let cleaned: String = decomposed
        .chars()
        .filter(|c| !is_combining_mark(*c) && (*c).is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .to_lowercase();
    let cleaned = cleaned.trim();
    let parts: Vec<&str> = cleaned.split_whitespace().collect();
    let filtered: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|p| {
            !matches!(
                *p,
                "dr" | "prof" | "ir" | "drs" | "s" | "m" | "si" | "kom" | "mm"
            )
        })
        .collect();
    filtered.join(" ")
}

/// Jaro-Winkler similarity (0..1). Used by weak dedup keys and F29.
pub fn jaro_winkler(a: &str, b: &str) -> f64 {
    use strsim::jaro_winkler;
    if a == b {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    jaro_winkler(a, b)
}

/// Language detection returning ISO 639-1 where determinable.
pub fn detect_lang(text: &str) -> Option<String> {
    if text.trim().chars().count() < 12 {
        return None;
    }
    whatlang::detect(text)
        .filter(|i| i.is_reliable())
        .map(|i| i.lang().code().to_string())
}

/// Expand "judul persis" tokens: split a query into required phrases and free terms.
pub fn split_quoted(q: &str) -> (Vec<String>, String) {
    let mut phrases = Vec::new();
    let mut rest = String::new();
    let mut in_q = false;
    let mut cur = String::new();
    for c in q.chars() {
        match c {
            '"' | '\u{201C}' | '\u{201D}' => {
                if in_q {
                    let p = cur.trim();
                    if p.len() > 1 {
                        phrases.push(p.to_string());
                    }
                    cur.clear();
                }
                in_q = !in_q;
            }
            _ if in_q => cur.push(c),
            _ => rest.push(c),
        }
    }
    if in_q && !cur.trim().is_empty() {
        phrases.push(cur.trim().to_string());
    }
    (phrases, rest.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doi_normalization_strips_prefix_and_case() {
        assert_eq!(
            norm_doi("https://doi.org/10.1038/S41586-020-2649-2"),
            Some("10.1038/s41586-020-2649-2".into())
        );
        assert_eq!(norm_doi("doi:10.1000/xyz."), Some("10.1000/xyz".into()));
        assert_eq!(norm_doi("not a doi"), None);
    }

    #[test]
    fn isbn_conversion_and_validation() {
        assert_eq!(norm_isbn("0-306-40615-2"), Some("9780306406157".into()));
        assert!(norm_isbn("9780306406157").is_some());
        assert!(norm_isbn("9780306406158").is_none());
    }

    #[test]
    fn issn_checksum() {
        assert!(issn_valid("0378-5955"));
        assert!(!issn_valid("0378-5956"));
    }

    #[test]
    fn title_normalization_is_stable_across_punctuation() {
        assert_eq!(
            norm_title("COVID-19: A Review of the Evidence"),
            norm_title("covid 19 — a review of evidence")
        );
    }

    #[test]
    fn jw_similarity_high_for_near_titles() {
        let a = norm_title("Deep learning for Indonesian sentiment analysis");
        let b = norm_title("Deep learning for Indonesian sentiment analyses!");
        assert!(jaro_winkler(&a, &b) > 0.94);
    }

    #[test]
    fn quoted_query_split() {
        let (p, r) = split_quoted("\"machine learning\" kesehatan aceh");
        assert_eq!(p, vec!["machine learning".to_string()]);
        assert_eq!(r, "kesehatan aceh");
    }
}
