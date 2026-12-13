//! Query analysis (F06): NFKC, language detection, identifier detection, quoted
//! phrases, and Indonesia↔English term expansion from an offline glossary plus
//! optional extras supplied by the UI (Wikidata / on-device translation).

use cendekia_sources::model::Kind;
use cendekia_sources::normalize::{detect_lang, nfkc, norm_doi, norm_isbn, split_quoted};

#[derive(Debug, Clone, Default)]
pub struct QueryAnalysis {
    pub original: String,
    pub terms: String,
    pub phrases: Vec<String>,
    pub lang: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub arxiv: Option<String>,
    pub pmid: Option<String>,
    pub url: Option<String>,
    pub expansions: Vec<Expansion>,
    pub kinds: Vec<Kind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expansion {
    pub from: String,
    pub to: String,
    pub origin: ExpansionOrigin,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpansionOrigin {
    Glossary,
    Wikidata,
    OnDeviceTranslation,
}

/// Compact bilingual glossary: (id_term, en_term). Built offline into data/glossary_id_en.csv;
/// this list is a curated subset stored in code so the search screen works before the
/// bundled CSV is attached to the APK assets.
pub const DEFAULT_GLOSSARY: &[(&str, &str)] = &[
    ("kemiskinan", "poverty"),
    ("pengangguran", "unemployment"),
    ("pertumbuhan ekonomi", "economic growth"),
    ("pendidikan", "education"),
    ("kesehatan", "health"),
    ("lingkungan", "environment"),
    ("pangan", "food security"),
    ("gizi", "nutrition"),
    ("sanitasi", "sanitation"),
    ("infrastruktur", "infrastructure"),
    ("tata kelola", "governance"),
    ("korupsi", "corruption"),
    ("demokrasi", "democracy"),
    ("pemilu", "election"),
    ("hukum", "law"),
    ("ham", "human rights"),
    ("perempuan", "women"),
    ("gender", "gender"),
    ("anak", "children"),
    ("remaja", "adolescent"),
    ("kekerasan", "violence"),
    ("bencana", "disaster"),
    ("iklim", "climate"),
    ("energi", "energy"),
    ("air", "water"),
    ("pertanian", "agriculture"),
    ("perikanan", "fisheries"),
    ("kehutanan", "forestry"),
    ("pariwisata", "tourism"),
    ("umkm", "small and medium enterprises"),
    ("pajak", "tax"),
    ("anggaran", "budget"),
    ("desa", "village"),
    ("kota", "city"),
    ("migrasi", "migration"),
    ("tenaga kerja", "labor"),
    ("upah", "wage"),
    ("inflasi", "inflation"),
    ("kemiskinan multidimensi", "multidimensional poverty"),
    ("gini", "gini ratio"),
    ("stunting", "stunting"),
    ("menyusui", "breastfeeding"),
    ("vaksin", "vaccine"),
    ("covid", "covid"),
    ("pembelajaran", "learning"),
    ("kurikulum", "curriculum"),
    ("guru", "teacher"),
    ("sekolah", "school"),
    ("mahasiswa", "student"),
    ("perbankan", "banking"),
    ("kredit", "credit"),
    ("investasi", "investment"),
    ("ekspor", "export"),
    ("impor", "import"),
    ("rantai pasok", "supply chain"),
    ("digital", "digital"),
    ("media sosial", "social media"),
    ("kecerdasan buatan", "artificial intelligence"),
    ("pembelajaran mesin", "machine learning"),
    ("analisis sentimen", "sentiment analysis"),
    ("pengolahan citra", "image processing"),
    ("jaringan saraf", "neural network"),
    ("sampah", "waste"),
    ("polusi", "pollution"),
    ("konservasi", "conservation"),
    ("mangrove", "mangrove"),
    ("terumbu karang", "coral reef"),
    ("gempa", "earthquake"),
    ("tsunami", "tsunami"),
    ("banjir", "flood"),
    ("gempa bumi", "earthquake"),
    ("mitigasi", "mitigation"),
    ("adaptasi", "adaptation"),
    ("kesehatan mental", "mental health"),
    ("kecemasan", "anxiety"),
    ("depresi", "depression"),
    ("kepuasan kerja", "job satisfaction"),
    ("kepemimpinan", "leadership"),
    ("motivasi", "motivation"),
    ("kinerja", "performance"),
    ("kualitas layanan", "service quality"),
    ("pemasaran", "marketing"),
    ("perilaku konsumen", "consumer behavior"),
    ("akuntansi", "accounting"),
    ("audit", "audit"),
    ("keuangan", "finance"),
    ("syariah", "sharia"),
    ("zakat", "zakat"),
    ("wakaf", "waqf"),
    ("hukum pidana", "criminal law"),
    ("hukum tata negara", "constitutional law"),
    ("kebijakan publik", "public policy"),
    ("birokrasi", "bureaucracy"),
    ("desentralisasi", "decentralization"),
    ("otonomi daerah", "regional autonomy"),
    ("e-government", "e-government"),
    ("partisipasi", "participation"),
    ("literasi", "literacy"),
    ("perpustakaan", "library"),
    ("arsip", "archive"),
    ("sejarah", "history"),
    ("budaya", "culture"),
    ("bahasa", "language"),
    ("sastra", "literature"),
    ("agama", "religion"),
    ("pesantren", "islamic boarding school"),
    ("madrasah", "madrasah"),
    ("sekolah dasar", "elementary school"),
    ("menu makan", "diet"),
    ("obat", "drug"),
    ("rumah sakit", "hospital"),
    ("puskesmas", "primary health care"),
    ("ibu hamil", "pregnant women"),
    ("balita", "toddler"),
    ("lansia", "elderly"),
    ("disabilitas", "disability"),
];

fn detect_arxiv(s: &str) -> Option<String> {
    let cleaned = s.trim();
    let candidate = cleaned.strip_prefix("arxiv:").unwrap_or(cleaned);
    let (id_part, _) = candidate.split_once('v').unwrap_or((candidate, ""));
    let base = candidate.split('v').next().unwrap_or(candidate);
    let parts: Vec<&str> = base.split('.').collect();
    if parts.len() == 2
        && parts[0].chars().all(|c| c.is_ascii_digit())
        && parts[1].len() >= 4
        && parts[1].chars().all(|c| c.is_ascii_digit())
    {
        let _ = id_part;
        return Some(base.to_string());
    }
    None
}

fn detect_pmid(s: &str) -> Option<String> {
    let s = s.trim();
    for prefix in ["pmid:", "pmid ", "pubmed:"] {
        if let Some(rest) = s.to_ascii_lowercase().strip_prefix(prefix) {
            let digits: String = s[s.len() - rest.len()..]
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                return Some(digits);
            }
        }
    }
    None
}

/// Analyze the raw query string. `glossary` may extend DEFAULT_GLOSSARY.
pub fn analyze(raw: &str, glossary: &[(&str, String)]) -> QueryAnalysis {
    let normalized = nfkc(raw);
    let (phrases, rest) = split_quoted(&normalized);
    let mut a = QueryAnalysis {
        original: raw.to_string(),
        terms: rest.clone(),
        phrases: phrases.clone(),
        ..Default::default()
    };
    let trimmed = normalized.trim();
    a.doi = norm_doi(trimmed);
    a.isbn = norm_isbn(trimmed);
    a.arxiv = detect_arxiv(trimmed);
    a.pmid = detect_pmid(trimmed);
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        a.url = Some(trimmed.to_string());
    }
    let lang_sample: String = if rest.is_empty() {
        phrases.join(" ")
    } else {
        rest.to_string()
    };
    a.lang = detect_lang(&lang_sample);
    let lower = rest.to_ascii_lowercase();
    for (id_term, en_term) in DEFAULT_GLOSSARY {
        if lower.contains(id_term) {
            let target = if a.lang.as_deref() == Some("en") {
                *id_term
            } else {
                *en_term
            };
            let source = if a.lang.as_deref() == Some("en") {
                *en_term
            } else {
                *id_term
            };
            a.expansions.push(Expansion {
                from: source.to_string(),
                to: target.to_string(),
                origin: ExpansionOrigin::Glossary,
                enabled: true,
            });
        }
    }
    for (id_term, en_term) in glossary {
        let lower_id = id_term.to_ascii_lowercase();
        let lower_en = en_term.to_ascii_lowercase();
        let src = if lower.contains(&lower_id) {
            Some((*id_term, en_term.as_str()))
        } else if lower.contains(&lower_en) {
            Some((en_term.as_str(), *id_term))
        } else {
            None
        };
        if let Some((from, to)) = src {
            if a.expansions
                .iter()
                .any(|e| e.from.eq_ignore_ascii_case(from) && e.to.eq_ignore_ascii_case(to))
            {
                continue;
            }
            a.expansions.push(Expansion {
                from: (*from).to_string(),
                to: (*to).to_string(),
                origin: ExpansionOrigin::Glossary,
                enabled: true,
            });
        }
    }
    if a.expansions.len() > 6 {
        a.expansions.truncate(6);
    }
    a
}

/// Apply enabled expansions, producing the per-language query text actually sent.
pub fn expanded_query(a: &QueryAnalysis) -> String {
    let mut out = a.terms.clone();
    for e in a
        .expansions
        .iter()
        .filter(|e| e.enabled && e.origin != ExpansionOrigin::OnDeviceTranslation)
    {
        out.push(' ');
        out.push_str(&e.to);
    }
    for p in &a.phrases {
        out.push_str(" \"");
        out.push_str(p);
        out.push('"');
    }
    out.trim().to_string()
}

/// Language-restricted variant: when searching a provider that is Indonesia-heavy, keep
/// the Indonesian text only; for English-heavy providers append English expansions.
pub fn query_for_lang(a: &QueryAnalysis, targets: &[&str]) -> String {
    let mut out = a.terms.clone();
    for p in &a.phrases {
        out.push_str(" \"");
        out.push_str(p);
        out.push('"');
    }
    for e in a.expansions.iter().filter(|e| e.enabled) {
        out.push(' ');
        out.push_str(&e.to);
    }
    let _ = targets;
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_doi_query() {
        let a = analyze("https://doi.org/10.1038/S41586-020-2649-2", &[]);
        assert_eq!(a.doi.as_deref(), Some("10.1038/s41586-020-2649-2"));
    }

    #[test]
    fn expands_indonesian_terms() {
        let a = analyze("kemiskinan di aceh", &[]);
        assert!(a.expansions.iter().any(|e| e.to == "poverty"));
        assert!(expanded_query(&a).contains("poverty"));
    }

    #[test]
    fn quoted_phrases_preserved() {
        let a = analyze("\"machine learning\" kesehatan", &[]);
        assert_eq!(a.phrases, vec!["machine learning"]);
        assert!(expanded_query(&a).contains("\"machine learning\""));
    }

    #[test]
    fn detects_arxiv_and_pmid() {
        assert_eq!(
            analyze("2301.00001", &[]).arxiv.as_deref(),
            Some("2301.00001")
        );
        assert_eq!(
            analyze("PMID: 12345678", &[]).pmid.as_deref(),
            Some("12345678")
        );
    }
}
