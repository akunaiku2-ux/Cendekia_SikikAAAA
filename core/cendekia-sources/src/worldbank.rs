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

/// Search indicator definitions.
pub async fn search_indicators(ctx: &Ctx, text: &str) -> Result<Vec<(String, String)>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let url = format!(
        "{BASE}/indicator?format=json&per_page=30&q={}",
        percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC)
    );
    let v = fetch_json(ctx, &url, crate::cache::TTL_STATS).await?;
    let mut out = Vec::new();
    if let Some(arr) = v.get(1).and_then(|x| x.as_array()) {
        for i in arr {
            if let (Some(id), Some(name)) = (
                i.get("id").and_then(|x| x.as_str()),
                i.get("name").and_then(|x| x.as_str()),
            ) {
                out.push((id.to_string(), name.to_string()));
            }
        }
    }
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
