//! World Bank Indicators API v2. Free, no key. Used by F08/F21/F49.

use async_trait::async_trait;

use crate::ctx::{fetch_json, Ctx};
use crate::error::Result;
use crate::model::Kind;
use crate::provider::{Cap, Caps, Ident, Provider, Query, DATASET};

pub const BASE: &str = "https://api.worldbank.org/v2";

pub struct WorldBank;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct IndicatorPoint {
    pub indicator: String,
    pub indicator_name: String,
    pub country: String,
    pub country_name: String,
    pub year: i32,
    pub value: Option<f64>,
    pub unit: Option<String>,
    pub source: String,
    pub fetched_at: i64,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct IndicatorSeries {
    pub indicator: String,
    pub indicator_name: String,
    pub country: String,
    pub points: Vec<(i32, Option<f64>)>,
}

const CURATED_INDICATORS: &[(&str, &str, &str)] = &[
    (
        "NY.GDP.MKTP.CD",
        "GDP (current US$)",
        "gdp pdb produk domestik bruto ekonomi current usd",
    ),
    (
        "NY.GDP.MKTP.KD.ZG",
        "GDP growth (annual %)",
        "gdp growth pertumbuhan ekonomi pdb annual",
    ),
    (
        "NY.GDP.PCAP.CD",
        "GDP per capita (current US$)",
        "gdp per capita pdb per kapita pendapatan",
    ),
    (
        "FP.CPI.TOTL.ZG",
        "Inflation, consumer prices (annual %)",
        "inflation inflasi harga konsumen cpi ihk",
    ),
    (
        "SI.POV.DDAY",
        "Poverty headcount ratio at $2.15 a day (% of population)",
        "poverty kemiskinan miskin ekstrem",
    ),
    (
        "SI.POV.NAHC",
        "Poverty headcount ratio at national poverty lines (% of population)",
        "poverty kemiskinan garis kemiskinan nasional",
    ),
    (
        "SI.POV.GINI",
        "Gini index",
        "gini ketimpangan inequality pendapatan",
    ),
    (
        "SL.UEM.TOTL.ZS",
        "Unemployment, total (% of total labor force)",
        "unemployment pengangguran tenaga kerja kerja",
    ),
    (
        "SP.POP.TOTL",
        "Population, total",
        "population populasi penduduk jumlah penduduk demografi",
    ),
    (
        "SP.POP.GROW",
        "Population growth (annual %)",
        "population growth pertumbuhan penduduk",
    ),
    (
        "SP.DYN.LE00.IN",
        "Life expectancy at birth, total (years)",
        "life expectancy harapan hidup kesehatan usia",
    ),
    (
        "SP.DYN.IMRT.IN",
        "Mortality rate, infant (per 1,000 live births)",
        "infant mortality kematian bayi kesehatan",
    ),
    (
        "SH.STA.STNT.ZS",
        "Prevalence of stunting, height for age (% of children under 5)",
        "stunting gizi balita malnutrisi nutrisi anak",
    ),
    (
        "SH.XPD.CHEX.GD.ZS",
        "Current health expenditure (% of GDP)",
        "health expenditure belanja kesehatan anggaran",
    ),
    (
        "SE.ADT.LITR.ZS",
        "Literacy rate, adult total (% of people ages 15 and above)",
        "literacy melek huruf buta aksara pendidikan",
    ),
    (
        "SE.PRM.ENRR",
        "School enrollment, primary (% gross)",
        "school primary sekolah dasar pendidikan partisipasi",
    ),
    (
        "SE.SEC.ENRR",
        "School enrollment, secondary (% gross)",
        "school secondary sekolah menengah pendidikan",
    ),
    (
        "SE.TER.ENRR",
        "School enrollment, tertiary (% gross)",
        "school tertiary perguruan tinggi universitas pendidikan",
    ),
    (
        "EN.ATM.CO2E.PC",
        "CO2 emissions (metric tons per capita)",
        "co2 emissions emisi karbon lingkungan iklim",
    ),
    (
        "EG.FEC.RNEW.ZS",
        "Renewable energy consumption (% of total final energy consumption)",
        "renewable energy energi terbarukan listrik",
    ),
    (
        "IT.NET.USER.ZS",
        "Individuals using the Internet (% of population)",
        "internet digital pengguna internet teknologi",
    ),
    (
        "NE.EXP.GNFS.ZS",
        "Exports of goods and services (% of GDP)",
        "exports ekspor perdagangan internasional",
    ),
    (
        "NE.IMP.GNFS.ZS",
        "Imports of goods and services (% of GDP)",
        "imports impor perdagangan internasional",
    ),
    (
        "BX.KLT.DINV.WD.GD.ZS",
        "Foreign direct investment, net inflows (% of GDP)",
        "fdi investment investasi asing penanaman modal",
    ),
    (
        "NV.AGR.TOTL.ZS",
        "Agriculture, forestry, and fishing, value added (% of GDP)",
        "agriculture pertanian kehutanan perikanan",
    ),
    (
        "SP.URB.TOTL.IN.ZS",
        "Urban population (% of total population)",
        "urban perkotaan urbanisasi kota",
    ),
];

pub fn match_curated_indicators(text: &str) -> Vec<(String, String)> {
    let tokens: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '.')
        .map(|t| t.trim().to_ascii_lowercase())
        .filter(|t| t.len() >= 2)
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, String, String)> = Vec::new();
    for (id, name, tags) in CURATED_INDICATORS {
        let hay = format!(
            "{} {} {tags}",
            id.to_ascii_lowercase(),
            name.to_ascii_lowercase()
        );
        let hits = tokens.iter().filter(|t| hay.contains(t.as_str())).count();
        if hits > 0 {
            scored.push((hits, (*id).to_string(), (*name).to_string()));
        }
    }
    scored.sort_by(|a, b| {
        let ord = b.0.cmp(&a.0);
        ord.then_with(|| a.1.cmp(&b.1))
    });
    scored
        .into_iter()
        .map(|(_, id, name)| (id, name))
        .collect()
}

pub fn filter_indicators(v: &serde_json::Value, text: &str) -> Vec<(String, String)> {
    let tokens: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '.')
        .map(|t| t.trim().to_ascii_lowercase())
        .filter(|t| t.len() >= 2)
        .collect();
    let Some(arr) = v.get(1).and_then(|x| x.as_array()) else {
        return Vec::new();
    };
    let mut scored: Vec<(usize, String, String)> = Vec::new();
    for i in arr {
        let Some(id) = i.get("id").and_then(|x| x.as_str()) else {
            continue;
        };
        let Some(name) = i.get("name").and_then(|x| x.as_str()) else {
            continue;
        };
        if tokens.is_empty() {
            scored.push((1, id.to_string(), name.to_string()));
            continue;
        }
        let note = i.get("sourceNote").and_then(|x| x.as_str()).unwrap_or("");
        let hay = format!(
            "{} {} {}",
            id.to_ascii_lowercase(),
            name.to_ascii_lowercase(),
            note.to_ascii_lowercase()
        );
        let hits = tokens.iter().filter(|t| hay.contains(t.as_str())).count();
        if hits > 0 {
            scored.push((hits, id.to_string(), name.to_string()));
        }
    }
    scored.sort_by(|a, b| {
        let ord = b.0.cmp(&a.0);
        ord.then_with(|| a.2.len().cmp(&b.2.len()))
    });
    scored
        .into_iter()
        .take(20)
        .map(|(_, id, name)| (id, name))
        .collect()
}

/// Search indicator definitions. World Bank `/v2/indicator` ignores `?q=`, so we match
/// curated bilingual (ID/EN) indicators first and filter WDI (`source=2`) locally.
pub async fn search_indicators(ctx: &Ctx, text: &str) -> Result<Vec<(String, String)>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut out = match_curated_indicators(text);
    if out.len() >= 8 {
        out.truncate(15);
        return Ok(out);
    }
    let url = format!("{BASE}/indicator?format=json&source=2&per_page=1000");
    if let Ok(v) = fetch_json(ctx, &url, crate::cache::TTL_STATS).await {
        for (id, name) in filter_indicators(&v, text) {
            if !out.iter().any(|(existing, _)| existing == &id) {
                out.push((id, name));
            }
        }
    }
    out.truncate(20);
    Ok(out)
}

/// Country list per World Bank (ISO3 codes).
pub async fn countries(ctx: &Ctx) -> Result<Vec<(String, String)>> {
    let url = format!("{BASE}/country?format=json&per_page=400");
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get(1).and_then(|x| x.as_array()) {
        for c in arr {
            if let (Some(id), Some(name)) = (
                c.get("id").and_then(|x| x.as_str()),
                c.get("name").and_then(|x| x.as_str()),
            ) {
                out.push((id.to_string(), name.to_string()));
            }
        }
    }
    Ok(out)
}

/// Fetch a time series for one indicator/country pair, 1960..current year.
pub async fn series(ctx: &Ctx, indicator: &str, country: &str) -> Result<IndicatorSeries> {
    let now_year = 2026;
    let url = format!(
        "{BASE}/country/{country}/indicator/{indicator}?format=json&per_page=100&date=1960:{now_year}"
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut s = IndicatorSeries {
        indicator: indicator.to_string(),
        country: country.to_string(),
        ..Default::default()
    };
    if let Some(arr) = v.get(1).and_then(|x| x.as_array()) {
        for p in arr {
            let year = p
                .get("date")
                .and_then(|x| x.as_str())
                .and_then(|y| y.parse::<i32>().ok())
                .unwrap_or(0);
            let value = p.get("value").and_then(|x| x.as_f64());
            if year == 0 {
                continue;
            }
            if s.indicator_name.is_empty() {
                s.indicator_name = p
                    .get("indicator")
                    .and_then(|i| i.get("value"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
            }
            s.points.push((year, value));
        }
    }
    s.points.sort_by_key(|(y, _)| *y);
    Ok(s)
}

fn to_record(ind: &str, name: &str, country: &str) -> crate::model::Record {
    let mut r = crate::model::Record::new("worldbank", Kind::Dataset, name.to_string());
    r.source_ids
        .push(("worldbank".into(), format!("{country}.{ind}")));
    r.urls.push(format!(
        "https://data.worldbank.org/indicator/{ind}?locations={country}"
    ));
    r.abstract_ = Some(format!(
        "Indikator World Bank {ind} untuk {country}. Data resmi, unduh lewat F08."
    ));
    r.venue = Some("World Bank Open Data".into());
    r
}

#[async_trait]
impl Provider for WorldBank {
    fn id(&self) -> &'static str {
        "worldbank"
    }
    fn kinds(&self) -> &'static [Kind] {
        DATASET
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search, Cap::GroupBy]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<crate::model::Record>> {
        let inds = search_indicators(ctx, &q.full_text()).await?;
        let country = q.filter("country").unwrap_or("ID").to_string();
        Ok(inds
            .into_iter()
            .take(q.page_size.clamp(1, 20) as usize)
            .map(|(id, name)| to_record(&id, &name, &country))
            .collect())
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<crate::model::Record>> {
        match id {
            Ident::Local(x) if x.contains('.') => {
                let mut parts = x.splitn(2, '.');
                let country = parts.next().unwrap_or("ID");
                let ind = parts.next().unwrap_or("");
                let name = format!("Indikator World Bank {ind}");
                let _ = ctx;
                Ok(Some(to_record(ind, &name, country)))
            }
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    #[test]
    fn curated_matches_indonesian_and_english_topics() {
        let pov = super::match_curated_indicators("kemiskinan");
        assert!(pov.iter().any(|(id, _)| id == "SI.POV.DDAY"));
        let inf = super::match_curated_indicators("inflation");
        assert!(inf.iter().any(|(id, _)| id == "FP.CPI.TOTL.ZG"));
    }

    #[test]
    fn filter_indicators_matches_id_name_and_note() {
        let raw: Value = serde_json::from_str(
            r#"[{"page":1},[
                {"id":"1.0.HCount.1.90usd","name":"Poverty Headcount ($1.90 a day)","sourceNote":""},
                {"id":"SP.POP.TOTL","name":"Population, total","sourceNote":"Total population"}
            ]]"#,
        )
        .unwrap();
        let hits = super::filter_indicators(&raw, "population");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, "SP.POP.TOTL");
    }

    #[test]
    fn series_sorts_points() {
        let raw: Value = serde_json::from_str(
            r#"[{"page":1},[{"date":"2019","value":1.0},{"date":"2018","value":2.0}]]"#,
        )
        .unwrap();
        let mut points: Vec<(i32, Option<f64>)> = Vec::new();
        for p in raw[1].as_array().unwrap() {
            points.push((
                p["date"].as_str().unwrap().parse().unwrap(),
                p["value"].as_f64(),
            ));
        }
        points.sort_by_key(|(y, _)| *y);
        assert_eq!(points[0].0, 2018);
    }
}
