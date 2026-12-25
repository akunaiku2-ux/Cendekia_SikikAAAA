//! F48 in-device CSV analysis: type detection, descriptive stats, frequency,
//! histogram, scatter correlation, OLS regression, t-test, one-way ANOVA, chi-square.
//! Limits: 20 MB / 200k rows with a clear message.

use serde::{Deserialize, Serialize};

pub const MAX_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_ROWS: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColType {
    Numeric,
    Text,
    DateLike,
    Empty,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Column {
    pub name: String,
    pub type_: ColType,
    pub non_empty: usize,
    pub missing: usize,
    pub mean: Option<f64>,
    pub sd: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub median: Option<f64>,
    pub unique: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

fn is_date_like(s: &str) -> bool {
    let s = s.trim();
    (s.len() >= 8
        && s.len() <= 10
        && s.contains('-')
        && s.chars().filter(|c| c.is_ascii_digit()).count() >= 6)
        || (s.contains('/') && s.chars().filter(|c| c.is_ascii_digit()).count() >= 6)
}

fn parse_number(s: &str) -> Option<f64> {
    let cleaned = s.trim().replace([' ', '%'], "");
    if cleaned.is_empty() {
        return None;
    }
    // Handle 1.234,56 (id) and 1,234.56 (en)
    let has_comma = cleaned.contains(',');
    let has_dot = cleaned.contains('.');
    let normalized = if has_comma && has_dot {
        if cleaned.rfind(',') > cleaned.rfind('.') {
            cleaned.replace('.', "").replace(',', ".")
        } else {
            cleaned.replace(',', "")
        }
    } else if has_comma {
        let after = cleaned.rsplit(',').next().unwrap_or("");
        if after.len() == 3 {
            cleaned.replace(',', "")
        } else {
            cleaned.replace(',', ".")
        }
    } else {
        cleaned
    };
    normalized.parse().ok()
}

pub fn detect_type(values: impl Iterator<Item = String>) -> ColType {
    let mut numeric = 0;
    let mut datelike = 0;
    let mut nonempty = 0;
    for v in values {
        if v.trim().is_empty() {
            continue;
        }
        nonempty += 1;
        if parse_number(&v).is_some() {
            numeric += 1;
        } else if is_date_like(&v) {
            datelike += 1;
        }
    }
    if nonempty == 0 {
        ColType::Empty
    } else if numeric as f64 / nonempty as f64 >= 0.9 {
        ColType::Numeric
    } else if datelike as f64 / nonempty as f64 >= 0.9 {
        ColType::DateLike
    } else {
        ColType::Text
    }
}

pub fn parse_csv(bytes: &[u8]) -> Result<Table, String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!(
            "Berkas melebihi batas {} MB.",
            MAX_BYTES / (1024 * 1024)
        ));
    }
    // delimiter detection on the first line
    let text = String::from_utf8_lossy(bytes);
    let first_line = text.lines().next().unwrap_or("");
    let delim = b";\t,"
        .iter()
        .copied()
        .max_by_key(|d| first_line.bytes().filter(|b| b == d).count())
        .unwrap_or(b',');
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .flexible(true)
        .from_reader(bytes);
    let headers = rdr
        .headers()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();
    let mut rows = Vec::new();
    for rec in rdr.records() {
        if rows.len() >= MAX_ROWS {
            return Err(format!("Baris melebihi batas {MAX_ROWS}."));
        }
        let r = rec.map_err(|e| e.to_string())?;
        rows.push(r.iter().map(|s| s.to_string()).collect());
    }
    Ok(Table { headers, rows })
}

pub fn describe(table: &Table) -> Vec<Column> {
    let mut out = Vec::new();
    for (ci, name) in table.headers.iter().enumerate() {
        let values: Vec<String> = table
            .rows
            .iter()
            .filter_map(|r| r.get(ci).cloned())
            .collect();
        let type_ = detect_type(values.clone().into_iter());
        let non_empty = values.iter().filter(|v| !v.trim().is_empty()).count();
        let missing = values.len() - non_empty;
        let mut unique_set = std::collections::HashSet::new();
        for v in &values {
            unique_set.insert(v.clone());
        }
        let mut nums: Vec<f64> = values.iter().filter_map(|v| parse_number(v)).collect();
        nums.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let (mean, sd, min, max, median) = if nums.is_empty() || type_ != ColType::Numeric {
            (None, None, None, None, None)
        } else {
            let n = nums.len() as f64;
            let mean = nums.iter().sum::<f64>() / n;
            let sd =
                (nums.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0)).sqrt();
            let median = if nums.len() % 2 == 0 {
                (nums[nums.len() / 2 - 1] + nums[nums.len() / 2]) / 2.0
            } else {
                nums[nums.len() / 2]
            };
            (
                Some(mean),
                Some(sd),
                nums.first().copied(),
                nums.last().copied(),
                Some(median),
            )
        };
        out.push(Column {
            name: name.clone(),
            type_,
            non_empty,
            missing,
            mean,
            sd,
            min,
            max,
            median,
            unique: unique_set.len(),
        });
    }
    out
}

pub fn numeric_column(table: &Table, name: &str) -> Option<Vec<Option<f64>>> {
    let idx = table.headers.iter().position(|h| h == name)?;
    Some(
        table
            .rows
            .iter()
            .map(|r| r.get(idx).and_then(|v| parse_number(v)))
            .collect(),
    )
}

pub fn frequencies(table: &Table, name: &str, top: usize) -> Vec<(String, usize)> {
    let Some(idx) = table.headers.iter().position(|h| h == name) else {
        return vec![];
    };
    let mut map: std::collections::HashMap<String, usize> = Default::default();
    for r in &table.rows {
        if let Some(v) = r.get(idx) {
            if !v.trim().is_empty() {
                *map.entry(v.trim().to_string()).or_default() += 1;
            }
        }
    }
    let mut out: Vec<(String, usize)> = map.into_iter().collect();
    out.sort_by_key(|b| std::cmp::Reverse(b.1));
    out.truncate(top);
    out
}

/// Histogram with fixed bins.
pub fn histogram(values: &[f64], bins: usize) -> (Vec<f64>, Vec<usize>) {
    let bins = bins.clamp(1, 50);
    let min = values.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    if !min.is_finite() || !max.is_finite() || (max - min).abs() < f64::EPSILON {
        return (vec![min], vec![values.len()]);
    }
    let width = (max - min) / bins as f64;
    let mut counts = vec![0usize; bins];
    let mut edges = Vec::with_capacity(bins + 1);
    for i in 0..=bins {
        edges.push(min + i as f64 * width);
    }
    for v in values {
        let idx = (((*v - min) / width).floor() as usize).min(bins - 1);
        counts[idx] += 1;
    }
    (edges, counts)
}

/// Pearson r between two columns ignoring rows with missing values.
pub fn pearson(x: &[Option<f64>], y: &[Option<f64>]) -> Option<(f64, usize)> {
    let pairs: Vec<(f64, f64)> = x
        .iter()
        .zip(y.iter())
        .filter_map(|(a, b)| Some(((*a)?, (*b)?)))
        .collect();
    let n = pairs.len();
    if n < 3 {
        return None;
    }
    let nf = n as f64;
    let mx = pairs.iter().map(|p| p.0).sum::<f64>() / nf;
    let my = pairs.iter().map(|p| p.1).sum::<f64>() / nf;
    let sxy: f64 = pairs.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let sxx: f64 = pairs.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let syy: f64 = pairs.iter().map(|p| (p.1 - my).powi(2)).sum();
    if sxx <= 0.0 || syy <= 0.0 {
        return None;
    }
    Some((sxy / (sxx * syy).sqrt(), n))
}

/// Spearman via ranks.
pub fn spearman(x: &[Option<f64>], y: &[Option<f64>]) -> Option<(f64, usize)> {
    let pairs: Vec<(f64, f64)> = x
        .iter()
        .zip(y.iter())
        .filter_map(|(a, b)| Some(((*a)?, (*b)?)))
        .collect();
    let n = pairs.len();
    if n < 3 {
        return None;
    }
    let rank = |v: &[f64]| -> Vec<f64> {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|a, b| {
            v[*a]
                .partial_cmp(&v[*b])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut ranks = vec![0.0; v.len()];
        let mut i = 0;
        while i < idx.len() {
            let mut j = i;
            while j + 1 < idx.len() && (v[idx[j + 1]] - v[idx[i]]).abs() < 1e-12 {
                j += 1;
            }
            let avg = ((i + j) as f64) / 2.0 + 1.0;
            for k in i..=j {
                ranks[idx[k]] = avg;
            }
            i = j + 1;
        }
        ranks
    };
    let rx = rank(&pairs.iter().map(|p| p.0).collect::<Vec<_>>());
    let ry = rank(&pairs.iter().map(|p| p.1).collect::<Vec<_>>());
    let mx = rx.iter().sum::<f64>() / n as f64;
    let my = ry.iter().sum::<f64>() / n as f64;
    let sxy: f64 = rx.iter().zip(&ry).map(|(a, b)| (a - mx) * (b - my)).sum();
    let sxx: f64 = rx.iter().map(|a| (a - mx).powi(2)).sum();
    let syy: f64 = ry.iter().map(|b| (b - my).powi(2)).sum();
    if sxx <= 0.0 || syy <= 0.0 {
        return None;
    }
    Some((sxy / (sxx * syy).sqrt(), n))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OlsResult {
    pub coefficients: Vec<f64>,
    pub std_errors: Vec<f64>,
    pub t_values: Vec<f64>,
    pub p_values: Vec<f64>,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub n: usize,
    pub df_resid: f64,
}

/// OLS with intercept. Inverse via Gauss-Jordan on X'X.
pub fn ols(y: &[Option<f64>], xs: &[Vec<Option<f64>>]) -> Option<OlsResult> {
    let mut rows: Vec<(f64, Vec<f64>)> = Vec::new();
    for (i, yv_opt) in y.iter().enumerate() {
        let Some(yv) = *yv_opt else { continue };
        let mut row = vec![1.0];
        let mut ok = true;
        for x in xs {
            match x.get(i).copied().flatten() {
                Some(v) => row.push(v),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            rows.push((yv, row));
        }
    }
    let n = rows.len();
    let k = xs.len() + 1;
    if n <= k {
        return None;
    }
    let mut xtx = vec![vec![0.0f64; k]; k];
    let mut xty = vec![0.0f64; k];
    for (yv, row) in &rows {
        for a in 0..k {
            for b in 0..k {
                xtx[a][b] += row[a] * row[b];
            }
            xty[a] += row[a] * yv;
        }
    }
    let inv = invert(&xtx)?;
    let beta: Vec<f64> = (0..k)
        .map(|i| (0..k).map(|j| inv[i][j] * xty[j]).sum())
        .collect();
    let mut sse = 0.0;
    let mut sst = 0.0;
    let my = rows.iter().map(|r| r.0).sum::<f64>() / n as f64;
    for (yv, row) in &rows {
        let pred: f64 = row.iter().zip(&beta).map(|(x, b)| x * b).sum();
        sse += (yv - pred).powi(2);
        sst += (yv - my).powi(2);
    }
    let df = (n - k) as f64;
    let mse = sse / df;
    let mut se = Vec::new();
    let mut tv = Vec::new();
    let mut pv = Vec::new();
    for i in 0..k {
        let var = inv[i][i] * mse;
        let s = var.sqrt();
        let t = if s > 0.0 { beta[i] / s } else { 0.0 };
        se.push(s);
        tv.push(t);
        pv.push(crate::stats::t_two_sided_p(t, df).unwrap_or(f64::NAN));
    }
    let r2 = if sst > 0.0 { 1.0 - sse / sst } else { 0.0 };
    let adj = 1.0 - (1.0 - r2) * (n as f64 - 1.0) / df;
    Some(OlsResult {
        coefficients: beta,
        std_errors: se,
        t_values: tv,
        p_values: pv,
        r_squared: r2,
        adj_r_squared: adj,
        n,
        df_resid: df,
    })
}

fn invert(m: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = m.len();
    let mut a: Vec<Vec<f64>> = m.to_vec();
    let mut inv = vec![vec![0.0; n]; n];
    for (i, row) in inv.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for col in 0..n {
        let mut pivot = col;
        for r in col..n {
            if a[r][col].abs() > a[pivot][col].abs() {
                pivot = r;
            }
        }
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        inv.swap(col, pivot);
        let d = a[col][col];
        for c in 0..n {
            a[col][c] /= d;
            inv[col][c] /= d;
        }
        for r in 0..n {
            if r != col {
                let f = a[r][col];
                if f.abs() > 0.0 {
                    for c in 0..n {
                        a[r][c] -= f * a[col][c];
                        inv[r][c] -= f * inv[col][c];
                    }
                }
            }
        }
    }
    Some(inv)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupSummary {
    pub name: String,
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
}

pub fn groups(table: &Table, group_col: &str, value_col: &str) -> Vec<GroupSummary> {
    let (Some(gi), Some(vi)) = (
        table.headers.iter().position(|h| h == group_col),
        table.headers.iter().position(|h| h == value_col),
    ) else {
        return vec![];
    };
    let mut map: std::collections::BTreeMap<String, Vec<f64>> = Default::default();
    for r in &table.rows {
        if let (Some(g), Some(v)) = (r.get(gi), r.get(vi)) {
            if let Some(num) = parse_number(v) {
                map.entry(g.trim().to_string()).or_default().push(num);
            }
        }
    }
    map.into_iter()
        .map(|(name, vals)| {
            let n = vals.len();
            let mean = vals.iter().sum::<f64>() / n.max(1) as f64;
            let sd = if n > 1 {
                (vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt()
            } else {
                0.0
            };
            GroupSummary { name, n, mean, sd }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TTestResult {
    pub t: f64,
    pub df: f64,
    pub p: f64,
    pub mean1: f64,
    pub mean2: f64,
    pub n1: usize,
    pub n2: usize,
}

pub fn t_test_independent(a: &[f64], b: &[f64]) -> Option<TTestResult> {
    if a.len() < 2 || b.len() < 2 {
        return None;
    }
    let n1 = a.len() as f64;
    let n2 = b.len() as f64;
    let m1 = a.iter().sum::<f64>() / n1;
    let m2 = b.iter().sum::<f64>() / n2;
    let v1 = a.iter().map(|x| (x - m1).powi(2)).sum::<f64>() / (n1 - 1.0);
    let v2 = b.iter().map(|x| (x - m2).powi(2)).sum::<f64>() / (n2 - 1.0);
    let se = (v1 / n1 + v2 / n2).sqrt();
    if se == 0.0 {
        return None;
    }
    let t = (m1 - m2) / se;
    let df = (v1 / n1 + v2 / n2).powi(2)
        / ((v1 / n1).powi(2) / (n1 - 1.0) + (v2 / n2).powi(2) / (n2 - 1.0));
    Some(TTestResult {
        t,
        df,
        p: crate::stats::t_two_sided_p(t, df)?,
        mean1: m1,
        mean2: m2,
        n1: a.len(),
        n2: b.len(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnovaResult {
    pub f: f64,
    pub df1: f64,
    pub df2: f64,
    pub p: f64,
    pub groups: Vec<GroupSummary>,
}

pub fn anova_one_way(groups: &[Vec<f64>]) -> Option<AnovaResult> {
    let groups: Vec<&Vec<f64>> = groups.iter().filter(|g| !g.is_empty()).collect();
    let k = groups.len();
    if k < 2 {
        return None;
    }
    let n: usize = groups.iter().map(|g| g.len()).sum();
    if n <= k {
        return None;
    }
    let grand: f64 = groups.iter().flat_map(|g| g.iter()).sum::<f64>() / n as f64;
    let ssb: f64 = groups
        .iter()
        .map(|g| {
            let m = g.iter().sum::<f64>() / g.len() as f64;
            g.len() as f64 * (m - grand).powi(2)
        })
        .sum();
    let ssw: f64 = groups
        .iter()
        .map(|g| {
            let m = g.iter().sum::<f64>() / g.len() as f64;
            g.iter().map(|v| (v - m).powi(2)).sum::<f64>()
        })
        .sum();
    let df1 = (k - 1) as f64;
    let df2 = (n - k) as f64;
    let msb = ssb / df1;
    let msw = ssw / df2;
    if msw <= 0.0 {
        return None;
    }
    let f = msb / msw;
    let p = crate::stats::f_sf(f, df1, df2)?;
    let summaries = groups
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let mean = g.iter().sum::<f64>() / g.len() as f64;
            let sd = (g.iter().map(|v| (v - mean).powi(2)).sum::<f64>()
                / (g.len() as f64 - 1.0).max(1.0))
            .sqrt();
            GroupSummary {
                name: format!("G{}", i + 1),
                n: g.len(),
                mean,
                sd,
            }
        })
        .collect();
    Some(AnovaResult {
        f,
        df1,
        df2,
        p,
        groups: summaries,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChiSquareResult {
    pub chi2: f64,
    pub df: f64,
    pub p: f64,
    pub cells: Vec<Vec<f64>>,
}

/// Chi-square test of independence from a contingency table (counts).
pub fn chi_square(counts: &[Vec<f64>]) -> Option<ChiSquareResult> {
    let rows = counts.len();
    let cols = counts.first()?.len();
    if rows < 2
        || cols < 2
        || counts
            .iter()
            .any(|r| r.len() != cols || r.iter().any(|v| *v < 0.0))
    {
        return None;
    }
    let row_totals: Vec<f64> = counts.iter().map(|r| r.iter().sum()).collect();
    let col_totals: Vec<f64> = (0..cols)
        .map(|c| counts.iter().map(|r| r[c]).sum())
        .collect();
    let total: f64 = row_totals.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let mut chi2 = 0.0;
    for r in 0..rows {
        for c in 0..cols {
            let expected = row_totals[r] * col_totals[c] / total;
            if expected > 0.0 {
                chi2 += (counts[r][c] - expected).powi(2) / expected;
            }
        }
    }
    let df = ((rows - 1) * (cols - 1)) as f64;
    Some(ChiSquareResult {
        chi2,
        df,
        p: crate::stats::chi2_sf(chi2, df)?,
        cells: counts.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        parse_csv(b"kelompok,nilai\nA,10\nA,12\nA,11\nB,20\nB,22\nB,21\n").unwrap()
    }

    #[test]
    fn parses_and_describes_csv() {
        let t = table();
        assert_eq!(t.headers, vec!["kelompok", "nilai"]);
        let cols = describe(&t);
        assert_eq!(cols[0].type_, ColType::Text);
        assert_eq!(cols[1].type_, ColType::Numeric);
        assert!(cols[1].mean.unwrap() > 15.0);
    }

    #[test]
    fn handles_decimal_comma_and_semicolon() {
        let t = parse_csv("a;b\n1;2,5\n3;4,5\n".as_bytes()).unwrap();
        assert_eq!(t.rows.len(), 2);
        let nums = numeric_column(&t, "b").unwrap();
        assert!((nums[0].unwrap() - 2.5).abs() < 1e-9);
    }

    #[test]
    fn pearson_perfect_correlation() {
        let x: Vec<Option<f64>> = vec![Some(1.0), Some(2.0), Some(3.0)];
        let y: Vec<Option<f64>> = vec![Some(2.0), Some(4.0), Some(6.0)];
        let (r, n) = pearson(&x, &y).unwrap();
        assert!((r - 1.0).abs() < 1e-9);
        assert_eq!(n, 3);
    }

    #[test]
    fn ols_recovers_line() {
        let y: Vec<Option<f64>> = vec![Some(3.0), Some(5.0), Some(7.0), Some(9.0)];
        let x = vec![vec![Some(0.0), Some(1.0), Some(2.0), Some(3.0)]];
        let r = ols(&y, &x).unwrap();
        assert!((r.coefficients[0] - 3.0).abs() < 1e-9);
        assert!((r.coefficients[1] - 2.0).abs() < 1e-9);
        assert!((r.r_squared - 1.0).abs() < 1e-9);
    }

    #[test]
    fn t_and_anova_and_chi2() {
        let t = t_test_independent(&[10.0, 12.0, 11.0], &[20.0, 22.0, 21.0]).unwrap();
        assert!(t.p < 0.01);
        let a = anova_one_way(&[vec![10.0, 12.0, 11.0], vec![20.0, 22.0, 21.0]]).unwrap();
        assert!(a.p < 0.01);
        let ch = chi_square(&[vec![10.0, 20.0], vec![20.0, 5.0]]).unwrap();
        assert!(ch.chi2 > 0.0);
        assert!(chi_square(&[vec![10.0, 20.0], vec![20.0]]).is_none());
    }

    #[test]
    fn histogram_bins_sum_to_n() {
        let (edges, counts) = histogram(&[1.0, 2.0, 3.0, 4.0, 5.0], 5);
        assert_eq!(edges.len(), 6);
        assert_eq!(counts.iter().sum::<usize>(), 5);
    }
}
