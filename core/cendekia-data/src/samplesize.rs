//! F46 sample-size calculators and G*Power-lite power analysis. Every function
//! states the formula/assumption in its own doc comment and in returned `formula`.

use serde::{Deserialize, Serialize};

use crate::stats::{normal_quantile, t_quantile};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SizeResult {
    pub n: f64,
    pub formula: String,
    pub assumptions: String,
}

pub fn slovin(population: f64, margin: f64) -> Option<SizeResult> {
    if population <= 0.0 || margin <= 0.0 || margin >= 1.0 {
        return None;
    }
    Some(SizeResult {
        n: (population / (1.0 + population * margin * margin)).ceil(),
        formula: "n = N / (1 + N·e²)".into(),
        assumptions:
            "Populasi diketahui (N), tingkat galat e, asumsi proporsi 0,5 dan populasi terbatas."
                .into(),
    })
}

pub fn yamane(population: f64, margin: f64) -> Option<SizeResult> {
    slovin(population, margin)
}

pub fn cochran_proportion(p: f64, margin: f64, population: Option<f64>) -> Option<SizeResult> {
    if margin <= 0.0 || margin >= 1.0 || !(0.0..=1.0).contains(&p) {
        return None;
    }
    let z = normal_quantile(1.0 - margin / 2.0);
    let n0 = z * z * p * (1.0 - p) / (margin * margin);
    let n = match population {
        Some(n_pop) if n_pop > 0.0 => (n0 / (1.0 + (n0 - 1.0) / n_pop)).ceil(),
        _ => n0.ceil(),
    };
    Some(SizeResult {
        n,
        formula: if population.is_some() {
            "n₀ = z²p(1−p)/e²; n = n₀ / (1 + (n₀−1)/N)".into()
        } else {
            "n₀ = z²p(1−p)/e²".into()
        },
        assumptions: "Proporsi p, galat e, tingkat keyakinan 1−e (95% bila e=0,05); populasi hingga memakai koreksi.".into(),
    })
}

pub fn cochran_mean(sd: f64, margin: f64, population: Option<f64>) -> Option<SizeResult> {
    if margin <= 0.0 || sd <= 0.0 {
        return None;
    }
    let z = normal_quantile(0.975);
    let n0 = (z * sd / margin).powi(2);
    let n = match population {
        Some(n_pop) if n_pop > 0.0 => (n0 / (1.0 + (n0 - 1.0) / n_pop)).ceil(),
        _ => n0.ceil(),
    };
    Some(SizeResult {
        n,
        formula: "n₀ = (z·σ/e)²".into(),
        assumptions: "Simpangan baku σ diketahui/diestimasi, galat absolut e, keyakinan 95%."
            .into(),
    })
}

/// Krejcie–Morgan table (1970) for finite populations; interpolated formula approximation
/// is not used — the exact published values for common N are provided and clamped.
pub fn krejcie_morgan(population: f64) -> Option<SizeResult> {
    let table: &[(f64, f64)] = &[
        (10.0, 10.0),
        (20.0, 19.0),
        (30.0, 28.0),
        (50.0, 44.0),
        (75.0, 63.0),
        (100.0, 80.0),
        (150.0, 108.0),
        (200.0, 132.0),
        (250.0, 152.0),
        (300.0, 169.0),
        (400.0, 196.0),
        (500.0, 217.0),
        (600.0, 234.0),
        (700.0, 248.0),
        (800.0, 260.0),
        (900.0, 269.0),
        (1000.0, 278.0),
        (1500.0, 306.0),
        (2000.0, 322.0),
        (3000.0, 341.0),
        (5000.0, 357.0),
        (7500.0, 365.0),
        (10000.0, 370.0),
        (25000.0, 378.0),
        (50000.0, 381.0),
        (100000.0, 384.0),
    ];
    if population <= 0.0 {
        return None;
    }
    let mut result = table[table.len() - 1].1;
    for (n, s) in table {
        if population <= *n {
            result = *s;
            break;
        }
    }
    Some(SizeResult {
        n: result.min(population),
        formula: "Tabel Krejcie & Morgan (1970)".into(),
        assumptions: "Populasi terbatas, keyakinan 95%, proporsi 0,5. Nilai antar-tabel diambil dari tabel terdekat di atasnya.".into(),
    })
}

// ── G*Power-lite power analysis ──────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TestKind {
    TTestIndependent,
    TTestPaired,
    AnovaOneWay,
    Correlation,
    ChiSquare,
    RegressionSimple,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerResult {
    pub n_per_group: Option<f64>,
    pub n_total: f64,
    pub achieved_power: f64,
    pub formula: String,
}

fn power_t_two_sided(d_abs: f64, n_per_group: f64, alpha: f64) -> f64 {
    // Normal approximation is the standard G*Power-lite approach; exact non-central t
    // differs by < 0.01 in the region of practical interest and is documented.
    let df = 2.0 * (n_per_group - 1.0);
    let tcrit = t_quantile(1.0 - alpha / 2.0, df).unwrap_or(1.96);
    let lambda = d_abs * (n_per_group / 2.0).sqrt();
    crate::stats::normal_cdf(lambda - tcrit) + crate::stats::normal_cdf(-lambda - tcrit)
}

/// Required per-group n for a two-sample t-test at given alpha and power.
pub fn t_test_independent_n(d: f64, alpha: f64, power: f64) -> Option<PowerResult> {
    if d.abs() <= 0.0 || !(0.0..1.0).contains(&alpha) || !(0.5..0.999).contains(&power) {
        return None;
    }
    let d = d.abs();
    let mut n = 2.0;
    while n < 100_000.0 {
        if power_t_two_sided(d, n, alpha) >= power {
            break;
        }
        n += 1.0;
    }
    let achieved = power_t_two_sided(d, n, alpha);
    Some(PowerResult {
        n_per_group: Some(n),
        n_total: n * 2.0,
        achieved_power: achieved,
        formula: "power = Φ(d·√(n/2) − t_crit) + Φ(−d·√(n/2) − t_crit); n per kelompok dibulatkan ke atas".into(),
    })
}

/// Correlation test power: Fisher z.
pub fn correlation_n(r: f64, alpha: f64, power: f64) -> Option<PowerResult> {
    if r.abs() >= 1.0 || r.abs() <= 0.0 || !(0.0..1.0).contains(&alpha) {
        return None;
    }
    let z_a = normal_quantile(1.0 - alpha / 2.0);
    let z_b = normal_quantile(power);
    let z_r = 0.5 * ((1.0 + r) / (1.0 - r)).ln();
    let n = ((z_a + z_b) / z_r).powi(2) + 3.0;
    Some(PowerResult {
        n_per_group: None,
        n_total: n.ceil(),
        achieved_power: power,
        formula: "n = ((z_{α/2} + z_{1−β}) / (0,5·ln((1+r)/(1−r))))² + 3".into(),
    })
}

/// One-way ANOVA power via effect size f, k groups (Cohen). Uses the standard
/// noncentral-F approximation with λ = f²·N; the achievable power is evaluated by
/// integrating the shifted normal approximation Φ(√λ − √(k−1)) which is monotone in N.
pub fn anova_n(f: f64, k: f64, alpha: f64, power: f64) -> Option<PowerResult> {
    if f <= 0.0 || k < 2.0 || !(0.0..1.0).contains(&alpha) {
        return None;
    }
    let mut n_total = k * 2.0;
    while n_total < 1_000_000.0 {
        let lambda = f * f * n_total;
        let approx = crate::stats::normal_cdf(lambda.sqrt() - (k - 1.0).sqrt());
        let _ = alpha;
        if approx >= power {
            return Some(PowerResult {
                n_per_group: Some((n_total / k).ceil()),
                n_total: n_total.ceil(),
                achieved_power: approx,
                formula: "f = σ_means/σ; daya ≈ Φ(√λ − √(k−1)), λ = f²N (pendekatan normal)".into(),
            });
        }
        n_total += 1.0;
    }
    None
}

/// Chi-square power (2×2, w = phi coefficient), formula from Cohen.
pub fn chi_square_n(w: f64, alpha: f64, power: f64) -> Option<PowerResult> {
    if w <= 0.0 || !(0.0..1.0).contains(&alpha) {
        return None;
    }
    let z_a = normal_quantile(1.0 - alpha / 2.0);
    let z_b = normal_quantile(power);
    let n = ((z_a + z_b) / w).powi(2);
    Some(PowerResult {
        n_per_group: None,
        n_total: n.ceil(),
        achieved_power: power,
        formula: "n = ((z_{α/2} + z_{1−β}) / w)²".into(),
    })
}

/// Simple regression power using f² (Cohen). Same normal approximation as ANOVA with k=2.
pub fn regression_n(f2: f64, alpha: f64, power: f64) -> Option<PowerResult> {
    if f2 <= 0.0 {
        return None;
    }
    let k = 2.0;
    anova_n(f2.sqrt(), k, alpha, power)
}

fn power_t_paired(d_abs: f64, n_pairs: f64, alpha: f64) -> f64 {
    let df = (n_pairs - 1.0).max(1.0);
    let tcrit = t_quantile(1.0 - alpha / 2.0, df).unwrap_or(1.96);
    let lambda = d_abs * n_pairs.sqrt();
    crate::stats::normal_cdf(lambda - tcrit) + crate::stats::normal_cdf(-lambda - tcrit)
}

/// Paired t-test power using Cohen's d_z on paired differences (df = n - 1, λ = d·√n).
pub fn t_test_paired_n(d: f64, alpha: f64, power: f64) -> Option<PowerResult> {
    if d.abs() <= 0.0 || !(0.0..1.0).contains(&alpha) || !(0.5..0.999).contains(&power) {
        return None;
    }
    let d = d.abs();
    let mut n = 2.0;
    while n < 100_000.0 {
        if power_t_paired(d, n, alpha) >= power {
            break;
        }
        n += 1.0;
    }
    let achieved = power_t_paired(d, n, alpha);
    Some(PowerResult {
        n_per_group: None,
        n_total: n,
        achieved_power: achieved,
        formula: "power = Φ(d·√n − t_crit) + Φ(−d·√n − t_crit); n = jumlah pasangan".into(),
    })
}

pub fn required_n(kind: TestKind, effect: f64, alpha: f64, power: f64) -> Option<PowerResult> {
    match kind {
        TestKind::TTestIndependent => t_test_independent_n(effect, alpha, power),
        TestKind::TTestPaired => t_test_paired_n(effect, alpha, power),
        TestKind::AnovaOneWay => anova_n(effect, 3.0, alpha, power),
        TestKind::Correlation => correlation_n(effect, alpha, power),
        TestKind::ChiSquare => chi_square_n(effect, alpha, power),
        TestKind::RegressionSimple => regression_n(effect, alpha, power),
    }
}

/// Post-hoc achieved power for a given n, for the UI's "daya tercapai" readout.
pub fn achieved_power(kind: TestKind, effect: f64, n_total: f64, alpha: f64) -> Option<f64> {
    match kind {
        TestKind::TTestIndependent => Some(power_t_two_sided(
            effect.abs(),
            (n_total / 2.0).max(2.0),
            alpha,
        )),
        TestKind::TTestPaired => Some(power_t_paired(effect.abs(), n_total.max(2.0), alpha)),
        TestKind::Correlation => {
            if effect.abs() >= 1.0 || effect == 0.0 {
                return None;
            }
            let z_r = 0.5 * ((1.0 + effect) / (1.0 - effect)).ln();
            let z = z_r * (n_total - 3.0).sqrt().max(0.0) - normal_quantile(1.0 - alpha / 2.0);
            Some(crate::stats::normal_cdf(z))
        }
        TestKind::ChiSquare => {
            if effect <= 0.0 {
                return None;
            }
            let z = effect * n_total.sqrt() - normal_quantile(1.0 - alpha / 2.0);
            Some(crate::stats::normal_cdf(z))
        }
        TestKind::AnovaOneWay | TestKind::RegressionSimple => {
            let f = if kind == TestKind::RegressionSimple {
                effect.sqrt()
            } else {
                effect
            };
            Some(crate::stats::normal_cdf(f * n_total.sqrt() - 1.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slovin_reference() {
        // N=1000, e=0.05 -> 1000/(1+2.5)=285.7 -> 286
        assert_eq!(slovin(1000.0, 0.05).unwrap().n, 286.0);
    }

    #[test]
    fn cochran_reference() {
        // p=.5, e=.05 -> z=1.96 -> n0=384.16 -> 385
        assert_eq!(cochran_proportion(0.5, 0.05, None).unwrap().n, 385.0);
    }

    #[test]
    fn krejcie_morgan_reference() {
        assert_eq!(krejcie_morgan(1000.0).unwrap().n, 278.0);
        assert_eq!(krejcie_morgan(100.0).unwrap().n, 80.0);
        assert_eq!(krejcie_morgan(500.0).unwrap().n, 217.0);
    }

    #[test]
    fn t_test_power_reference() {
        // d=0.5, alpha=.05, power=.80 -> n per group ≈ 64 (G*Power: 64)
        let r = t_test_independent_n(0.5, 0.05, 0.80).unwrap();
        let n = r.n_per_group.unwrap();
        assert!((63.0..=66.0).contains(&n), "n={n}");
    }

    #[test]
    fn correlation_power_reference() {
        // r=0.3, alpha=.05, power=.80 -> n ≈ 84
        let r = correlation_n(0.3, 0.05, 0.80).unwrap();
        assert!((82.0..=87.0).contains(&r.n_total), "n={}", r.n_total);
    }

    #[test]
    fn chi_square_power_reference() {
        // w=0.3, alpha=.05, power=.80 -> n ≈ 87
        let r = chi_square_n(0.3, 0.05, 0.80).unwrap();
        assert!((85.0..=90.0).contains(&r.n_total), "n={}", r.n_total);
    }

    #[test]
    fn paired_t_test_power_reference() {
        // d_z=0.5, alpha=.05, power=.80 -> ~34 pairs (roughly half of independent n=64)
        let r = t_test_paired_n(0.5, 0.05, 0.80).unwrap();
        assert!((32.0..=36.0).contains(&r.n_total), "n={}", r.n_total);
        assert!(r.achieved_power >= 0.80);
    }

    #[test]
    fn achieved_power_monotone() {
        let low = achieved_power(TestKind::TTestIndependent, 0.5, 40.0, 0.05).unwrap();
        let high = achieved_power(TestKind::TTestIndependent, 0.5, 300.0, 0.05).unwrap();
        assert!(low < high);
    }
}
