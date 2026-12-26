//! F08 unified data search: region + topic mapping, candidate indicators with sources,
//! multi-series assembly, CSV/JSON export with attribution.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SeriesPoint {
    pub year: i32,
    pub value: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DataSeries {
    pub id: String,
    pub name: String,
    pub source: String,
    pub unit: Option<String>,
    pub region: String,
    pub region_name: String,
    pub points: Vec<SeriesPoint>,
    pub attribution: String,
    pub fetched_at: i64,
}

/// Candidate shown *before* guessing: the user must pick explicitly.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IndicatorCandidate {
    pub id: String,
    pub name: String,
    pub source: String,
    pub unit: Option<String>,
    pub score: f64,
}

/// BPS province codes (BPS uses 2-digit province ids) for the region mentions most
/// frequently typed by Indonesian students. Unknown regions ask the user to pick.
pub const PROVINCES: &[(&str, &str)] = &[
    ("11", "Aceh"),
    ("12", "Sumatera Utara"),
    ("13", "Sumatera Barat"),
    ("14", "Riau"),
    ("15", "Jambi"),
    ("16", "Sumatera Selatan"),
    ("17", "Bengkulu"),
    ("18", "Lampung"),
    ("19", "Kepulauan Bangka Belitung"),
    ("21", "Kepulauan Riau"),
    ("31", "DKI Jakarta"),
    ("32", "Jawa Barat"),
    ("33", "Jawa Tengah"),
    ("34", "DI Yogyakarta"),
    ("35", "Jawa Timur"),
    ("36", "Banten"),
    ("51", "Bali"),
    ("52", "Nusa Tenggara Barat"),
    ("53", "Nusa Tenggara Timur"),
    ("61", "Kalimantan Barat"),
    ("62", "Kalimantan Tengah"),
    ("63", "Kalimantan Selatan"),
    ("64", "Kalimantan Timur"),
    ("65", "Kalimantan Utara"),
    ("71", "Sulawesi Utara"),
    ("72", "Sulawesi Tengah"),
    ("73", "Sulawesi Selatan"),
    ("74", "Sulawesi Tenggara"),
    ("75", "Gorontalo"),
    ("76", "Sulawesi Barat"),
    ("81", "Maluku"),
    ("82", "Maluku Utara"),
    ("91", "Papua"),
    ("92", "Papua Barat"),
    ("93", "Papua Selatan"),
    ("94", "Papua Tengah"),
    ("95", "Papua Pegunungan"),
    ("96", "Papua Barat Daya"),
];

/// ISO3 mapping for World Bank queries for Indonesian provinces (World Bank only
/// publishes national-level Indonesian data; sub-national requests are labelled).
pub fn worldbank_country_for_region(region_code: &str) -> &'static str {
    match region_code {
        "0000" => "IDN",
        _ => "IDN",
    }
}

/// Map a free-text region mention to (code, name), longest-match first.
pub fn map_region(text: &str) -> Option<(String, String)> {
    let lower = text.to_lowercase();
    let mut best: Option<(usize, &str, &str)> = None;
    for (code, name) in PROVINCES {
        let n = name.to_lowercase();
        if lower.contains(&n) && best.map(|(l, _, _)| n.len() > l).unwrap_or(true) {
            best = Some((n.len(), code, name));
        }
    }
    if let Some((_, code, name)) = best {
        return Some((code.to_string(), name.to_string()));
    }
    if lower.contains("indonesia") {
        return Some(("0000".into(), "Indonesia".into()));
    }
    None
}

/// Parse "kemiskinan Aceh 2015–2024" into topic, region, years.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedDataQuery {
    pub topic: String,
    pub region_code: Option<String>,
    pub region_name: Option<String>,
    pub year_from: Option<i32>,
    pub year_to: Option<i32>,
}

pub fn parse_query(text: &str) -> ParsedDataQuery {
    let mut q = ParsedDataQuery::default();
    let mut rest = text.to_string();
    if let Some((code, name)) = map_region(text) {
        q.region_code = Some(code);
        q.region_name = Some(name.clone());
        rest = rest.replace(&name, " ");
        let lower_name = name.to_lowercase();
        let lower_rest = rest.to_lowercase();
        if let Some(pos) = lower_rest.find(&lower_name) {
            let end = pos + lower_name.len();
            if rest.is_char_boundary(pos) && rest.is_char_boundary(end) {
                rest.replace_range(pos..end, " ");
            }
        }
    }
    // years: "2015–2024", "2015-2024", "2015 sampai 2024"
    let digits: Vec<String> = {
        let mut out = Vec::new();
        let mut cur = String::new();
        for c in text.chars() {
            if c.is_ascii_digit() {
                cur.push(c);
            } else {
                if cur.len() == 4 {
                    out.push(cur.clone());
                }
                cur.clear();
            }
        }
        if cur.len() == 4 {
            out.push(cur);
        }
        out
    };
    let years: Vec<i32> = digits
        .iter()
        .filter_map(|d| d.parse().ok())
        .filter(|y| (1900..=2100).contains(y))
        .collect();
    if years.len() >= 2 {
        q.year_from = Some(*years.iter().min().unwrap());
        q.year_to = Some(*years.iter().max().unwrap());
        for y in &years {
            rest = rest.replace(&y.to_string(), " ");
        }
    } else if years.len() == 1 {
        q.year_from = Some(years[0]);
        q.year_to = Some(years[0]);
        rest = rest.replace(&years[0].to_string(), " ");
    }
    q.topic = rest.split_whitespace().collect::<Vec<_>>().join(" ");
    q
}

/// Pick the year range from a series.
pub fn slice_years(
    points: &[(i32, Option<f64>)],
    from: Option<i32>,
    to: Option<i32>,
) -> Vec<SeriesPoint> {
    points
        .iter()
        .filter(|(y, _)| {
            from.map(|f| *y >= f).unwrap_or(true) && to.map(|t| *y <= t).unwrap_or(true)
        })
        .map(|(y, v)| SeriesPoint {
            year: *y,
            value: *v,
        })
        .collect()
}

/// CSV export with attribution columns for every row.
pub fn series_csv(series: &[DataSeries]) -> String {
    let mut out = String::from("series,region,source,year,value,unit,attribution,fetched_at\n");
    for s in series {
        for p in &s.points {
            out.push_str(&format!(
                "\"{}\",\"{}\",\"{}\",{},{},\"{}\",\"{}\",{}\n",
                s.name.replace('"', "\"\""),
                s.region_name.replace('"', "\"\""),
                s.source,
                p.year,
                p.value.map(|v| format!("{v}")).unwrap_or_default(),
                s.unit.clone().unwrap_or_default(),
                s.attribution.replace('"', "\"\""),
                s.fetched_at
            ));
        }
    }
    out
}

pub fn series_json(series: &[DataSeries]) -> String {
    serde_json::to_string_pretty(series).unwrap_or_else(|_| "[]".into())
}

/// Simple unit guess from indicator names (kept transparent in UI).
pub fn unit_hint(indicator: &str) -> Option<String> {
    let lower = indicator.to_lowercase();
    if lower.contains("percent") || lower.contains("persen") || lower.contains("share") {
        Some("%".into())
    } else if lower.contains("people") || lower.contains("jumlah") || lower.contains("population") {
        Some("orang".into())
    } else if lower.contains("us$") || lower.contains("usd") || lower.contains("dollar") {
        Some("USD".into())
    } else if lower.contains("idr") || lower.contains("rupiah") {
        Some("IDR".into())
    } else {
        None
    }
}

pub const WB_ATTRIBUTION: &str =
    "Sumber: World Bank Indicators API v2 (CC BY 4.0), diambil dari api.worldbank.org";
pub const BPS_ATTRIBUTION: &str =
    "Sumber: WebAPI BPS (Badan Pusat Statistik), diambil dari webapi.bps.go.id";

/// A number found in a pasted claim (F21): "kemiskinan Aceh 14,3% (2023)".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedClaim {
    pub value: Option<f64>,
    pub unit: Option<String>,
    pub region: Option<String>,
    pub year: Option<i32>,
}

/// Parse a free-text claim into its comparable parts. Decimal comma (14,3) is honoured.
pub fn parse_claim(text: &str) -> ParsedClaim {
    let mut out = ParsedClaim::default();
    let lower = text.to_lowercase();
    // numbers: "14,3%" / "14.3 persen" / "1.234,5"
    let mut best: Option<(usize, f64, Option<String>)> = None;
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit() || bytes[i] == '.' || bytes[i] == ',')
            {
                i += 1;
            }
            let raw: String = bytes[start..i].iter().collect();
            let numeric = if raw.contains(',') && !raw.contains('.') {
                raw.replace('.', "").replace(',', ".")
            } else {
                raw.replace(',', "")
            };
            if let Ok(v) = numeric.parse::<f64>() {
                let after: String = bytes[i..(i + 12).min(bytes.len())]
                    .iter()
                    .collect::<String>()
                    .to_lowercase();
                let unit = if after.contains('%') || after.contains("persen") {
                    Some("percent".to_string())
                } else if after.contains("juta") || after.contains("million") {
                    Some("million".to_string())
                } else if after.contains("ribu") || after.contains("thousand") {
                    Some("thousand".to_string())
                } else if v.fract() == 0.0 && (1900.0..=2100.0).contains(&v) {
                    None // looks like a year, keep looking
                } else {
                    Some("count".to_string())
                };
                let is_year = v.fract() == 0.0 && (1900.0..=2100.0).contains(&v);
                if !is_year && best.as_ref().map(|(s, _, _)| start < *s).unwrap_or(true) {
                    best = Some((start, v, unit));
                }
            }
        } else {
            i += 1;
        }
    }
    if let Some((_, v, unit)) = best {
        out.value = Some(v);
        out.unit = unit;
    }
    if let Some((_, name)) = map_region(text) {
        out.region = Some(name);
    }
    if out.value.is_none() {
        // explicit year only when no number was claimed
        for d in text.split(|c: char| !c.is_ascii_digit()) {
            if d.len() == 4 {
                if let Ok(y) = d.parse::<i32>() {
                    if (1900..=2100).contains(&y) {
                        out.year = Some(y);
                        break;
                    }
                }
            }
        }
    } else {
        for d in text.split(|c: char| !c.is_ascii_digit()) {
            if d.len() == 4 {
                if let Ok(y) = d.parse::<i32>() {
                    if (1900..=2100).contains(&y) && Some(y as f64) != out.value {
                        out.year = Some(y);
                        break;
                    }
                }
            }
        }
    }
    let _ = lower;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_indonesian_data_query() {
        let q = parse_query("kemiskinan Aceh 2015–2024");
        assert_eq!(q.region_code.as_deref(), Some("11"));
        assert_eq!(q.year_from, Some(2015));
        assert_eq!(q.year_to, Some(2024));
        assert!(q.topic.to_lowercase().contains("kemiskinan"));
    }

    #[test]
    fn maps_longest_province_name() {
        assert_eq!(map_region("data Jawa Barat 2020").unwrap().0, "32");
        assert_eq!(map_region("Sumatera Utara").unwrap().0, "12");
    }

    #[test]
    fn csv_has_attribution_columns() {
        let s = DataSeries {
            id: "x".into(),
            name: "Kemiskinan".into(),
            source: "bps".into(),
            unit: Some("%".into()),
            region: "11".into(),
            region_name: "Aceh".into(),
            points: vec![SeriesPoint {
                year: 2020,
                value: Some(15.2),
            }],
            attribution: BPS_ATTRIBUTION.into(),
            fetched_at: 1,
        };
        let csv = series_csv(&[s]);
        assert!(csv.starts_with("series,region,source"));
        assert!(csv.contains("15.2"));
        assert!(csv.contains("WebAPI BPS"));
    }

    #[test]
    fn slices_year_window() {
        let pts = vec![
            (2014, Some(1.0)),
            (2015, Some(2.0)),
            (2024, Some(3.0)),
            (2025, Some(4.0)),
        ];
        let out = slice_years(&pts, Some(2015), Some(2024));
        assert_eq!(out.len(), 2);
    }
}
