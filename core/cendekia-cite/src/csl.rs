//! CSL-style reference formatting. Styles are implemented natively for the formats
//! students actually need (APA 7, Harvard, IEEE, Vancouver, MLA, Chicago, ACS), and a
//! user-provided `.csl` file is validated and stored for namespacing but rendered with
//! the closest supported style — documented in KNOWN_LIMITS. Field mapping is explicit;
//! missing data renders the standard placeholder rather than an invented value.

use cendekia_sources::model::Record;

pub const BUILTIN_STYLES: &[(&str, &str)] = &[
    ("apa", "APA 7th edition"),
    ("harvard", "Harvard"),
    ("ieee", "IEEE"),
    ("vancouver", "Vancouver"),
    ("mla", "MLA 9"),
    ("chicago-author-date", "Chicago (author-date)"),
    ("chicago-notes", "Chicago (notes)"),
    ("acs", "ACS"),
    ("sinta", "SINTA / Indonesia umum"),
];

/// Validate a user-imported CSL file (root element + required metadata) without
/// pretending to fully interpret arbitrary CSL XML.
pub fn validate_csl(xml: &str) -> Result<String, String> {
    if !xml.contains("<style") {
        return Err("Berkas bukan CSL: elemen <style> tidak ditemukan.".into());
    }
    let title = xml
        .split("<title>")
        .nth(1)
        .and_then(|s| s.split("</title>").next())
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "CSL tanpa <title> pada <info>.".to_string())?;
    Ok(title)
}

fn surname(name: &str) -> String {
    let name = name.trim();
    if let Some((_, last)) = name.rsplit_once(' ') {
        last.to_string()
    } else {
        name.to_string()
    }
}

fn initials(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    if parts.len() <= 1 {
        return String::new();
    }
    parts[..parts.len() - 1]
        .iter()
        .filter_map(|p| p.chars().next())
        .map(|c| format!("{}.", c.to_uppercase()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn authors_apa(r: &Record) -> String {
    let names: Vec<String> = r
        .authors
        .iter()
        .map(|a| {
            let ini = initials(&a.name);
            if ini.is_empty() {
                surname(&a.name)
            } else {
                format!("{}, {}", surname(&a.name), ini)
            }
        })
        .collect();
    match names.len() {
        0 => "Anonim".to_string(),
        1 => names[0].clone(),
        2 => format!("{}, & {}", names[0], names[1]),
        n => format!("{}, … {}", names[0], names[n - 1]),
    }
}

fn authors_ieee(r: &Record) -> String {
    let names: Vec<String> = r
        .authors
        .iter()
        .map(|a| {
            let ini = initials(&a.name);
            if ini.is_empty() {
                surname(&a.name)
            } else {
                format!("{} {}", ini, surname(&a.name))
            }
        })
        .collect();
    if names.len() > 6 {
        format!("{} et al.", names[0])
    } else {
        names.join(", ")
    }
}

fn authors_vancouver(r: &Record) -> String {
    let mut names: Vec<String> = r
        .authors
        .iter()
        .map(|a| {
            let ini: String = initials(&a.name).replace(' ', "").replace('.', "");
            format!("{}{}", surname(&a.name), ini)
        })
        .collect();
    if names.len() > 6 {
        names.truncate(6);
        names.push("et al".into());
    }
    names.join(", ")
}

fn venue_or_none(s: Option<&str>) -> &str {
    s.unwrap_or("Tanpa nama terbitan")
}

/// One formatted bibliography entry.
pub fn format_entry(r: &Record, style: &str, index: usize) -> String {
    let year = r
        .year
        .map(|y| y.to_string())
        .unwrap_or_else(|| "t.t.".into());
    let title = &r.title;
    let venue = venue_or_none(r.venue.as_deref());
    let doi = r
        .doi
        .as_ref()
        .map(|d| format!(" https://doi.org/{d}"))
        .unwrap_or_default();
    let url = if r.doi.is_none() {
        r.urls.first().cloned().unwrap_or_default()
    } else {
        String::new()
    };
    let url_suffix = if url.is_empty() {
        String::new()
    } else {
        format!(" {url}")
    };
    match style {
        "apa" => format!(
            "{authors} ({year}). {title}. {venue}.{doi}{url_suffix}",
            authors = authors_apa(r),
        ),
        "harvard" => format!(
            "{authors} ({year}) '{title}', {venue}.{doi}",
            authors = authors_apa(r),
        ),
        "ieee" => format!(
            "[{index}] {authors}, \"{title},\" {venue}, {year}.{doi}",
            authors = authors_ieee(r),
        ),
        "vancouver" => format!(
            "{authors}. {title}. {venue}. {year}.{doi}",
            authors = authors_vancouver(r),
        ),
        "mla" => format!(
            "{authors}. \"{title}.\" {venue}, {year}.{doi}",
            authors = authors_apa(r),
        ),
        "chicago-author-date" => format!(
            "{authors}. {year}. \"{title}.\" {venue}.{doi}",
            authors = authors_apa(r),
        ),
        "chicago-notes" => format!(
            "[{index}] {authors}, \"{title},\" {venue} ({year}).{doi}",
            authors = authors_apa(r),
        ),
        "acs" => format!(
            "({index}) {authors}. {title}. {venue} {year}.{doi}",
            authors = authors_ieee(r),
        ),
        "sinta" => format!(
            "{authors} ({year}). {title}. {venue}.{doi}",
            authors = authors_apa(r),
        ),
        _ => format!(
            "{authors} ({year}). {title}. {venue}.{doi}",
            authors = authors_apa(r)
        ),
    }
}

/// Full bibliography for a set of records. Deterministic ordering: author, year, title.
pub fn bibliography(records: &[Record], style: &str) -> Vec<String> {
    let mut ordered: Vec<&Record> = records.iter().collect();
    ordered.sort_by(|a, b| {
        let ka = (
            a.authors
                .first()
                .map(|x| x.name.to_lowercase())
                .unwrap_or_default(),
            a.year.unwrap_or(0),
            a.title.clone(),
        );
        let kb = (
            b.authors
                .first()
                .map(|x| x.name.to_lowercase())
                .unwrap_or_default(),
            b.year.unwrap_or(0),
            b.title.clone(),
        );
        ka.cmp(&kb)
    });
    ordered
        .iter()
        .enumerate()
        .map(|(i, r)| format_entry(r, style, i + 1))
        .collect()
}

/// In-text citation for one or more records.
pub fn in_text(records: &[Record], style: &str) -> String {
    let numeric = matches!(style, "ieee" | "vancouver" | "acs" | "chicago-notes");
    if numeric {
        let nums: Vec<String> = (1..=records.len()).map(|i| i.to_string()).collect();
        format!("[{}]", nums.join(", "))
    } else {
        let parts: Vec<String> = records
            .iter()
            .filter_map(|r| {
                let a = r
                    .authors
                    .first()
                    .map(|a| surname(&a.name))
                    .unwrap_or_else(|| "Anonim".into());
                let y = r
                    .year
                    .map(|y| y.to_string())
                    .unwrap_or_else(|| "n.d.".into());
                let extra = if r.authors.len() > 2 { " et al." } else { "" };
                Some(format!("{a}{extra}, {y}"))
            })
            .collect();
        format!("({})", parts.join("; "))
    }
}

/// Quick "(Author, year, p. N)" citation used by the PDF reader (F34).
pub fn quick_author_year(record: &Record, page: Option<u32>) -> String {
    let author = record
        .authors
        .first()
        .map(|a| surname(&a.name))
        .unwrap_or_else(|| "Anonim".into());
    let year = record
        .year
        .map(|y| y.to_string())
        .unwrap_or_else(|| "t.t.".into());
    match page {
        Some(p) => format!("({author}, {year}, hlm. {p})"),
        None => format!("({author}, {year})"),
    }
}

/// Markdown rendering of a whole reference list (F36 export).
pub fn bibliography_markdown(records: &[Record], style: &str) -> String {
    let mut out = String::from("# Daftar Pustaka\n\n");
    for line in bibliography(records, style) {
        out.push_str("- ");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cendekia_sources::model::{Author, Kind};

    fn sample() -> Record {
        let mut r = Record::new("x", Kind::Article, "Analisis Kemiskinan di Aceh");
        r.authors = vec![Author {
            name: "Budi Santoso".into(),
            ..Default::default()
        }];
        r.year = Some(2020);
        r.venue = Some("Jurnal Ilmu Ekonomi".into());
        r.doi = Some("10.1/abc".into());
        r
    }

    #[test]
    fn apa_entry_has_expected_parts() {
        let e = format_entry(&sample(), "apa", 1);
        assert!(e.contains("Santoso, B."));
        assert!(e.contains("(2020)"));
        assert!(e.contains("https://doi.org/10.1/abc"));
    }

    #[test]
    fn ieee_entry_numbered() {
        let e = format_entry(&sample(), "ieee", 3);
        assert!(e.starts_with("[3]"));
        assert!(e.contains("B. Santoso"));
    }

    #[test]
    fn in_text_numeric_and_author_date() {
        assert_eq!(in_text(&[sample()], "ieee"), "[1]");
        assert_eq!(in_text(&[sample()], "apa"), "(Santoso, 2020)");
    }

    #[test]
    fn quick_citation_with_page() {
        assert_eq!(
            quick_author_year(&sample(), Some(12)),
            "(Santoso, 2020, hlm. 12)"
        );
    }

    #[test]
    fn csl_validation() {
        assert!(validate_csl("<style><info><title>X</title></info></style>").is_ok());
        assert!(validate_csl("<foo/>").is_err());
    }
}
