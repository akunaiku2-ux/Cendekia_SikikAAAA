//! Distribution helpers shared by the analysis, power and statcheck modules.
//! Central implementations; every other module calls these instead of re-deriving.

use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor, Normal, StudentsT};

pub fn t_two_sided_p(t: f64, df: f64) -> Option<f64> {
    let d = StudentsT::new(0.0, 1.0, df.max(1e-6)).ok()?;
    Some((2.0 * (1.0 - d.cdf(t.abs()))).clamp(0.0, 1.0))
}

pub fn t_quantile(p: f64, df: f64) -> Option<f64> {
    let d = StudentsT::new(0.0, 1.0, df.max(1e-6)).ok()?;
    Some(d.inverse_cdf(p))
}

pub fn f_sf(f: f64, df1: f64, df2: f64) -> Option<f64> {
    let d = FisherSnedecor::new(df1.max(1e-6), df2.max(1e-6)).ok()?;
    Some((1.0 - d.cdf(f.max(0.0))).clamp(0.0, 1.0))
}

pub fn chi2_sf(x: f64, df: f64) -> Option<f64> {
    let d = ChiSquared::new(df.max(1e-6)).ok()?;
    Some((1.0 - d.cdf(x.max(0.0))).clamp(0.0, 1.0))
}

pub fn normal_cdf(z: f64) -> f64 {
    Normal::new(0.0, 1.0).map(|d| d.cdf(z)).unwrap_or(0.5)
}

pub fn normal_quantile(p: f64) -> f64 {
    Normal::new(0.0, 1.0)
        .map(|d| d.inverse_cdf(p))
        .unwrap_or(0.0)
}

/// Cohen's d from two independent samples.
pub fn cohens_d(m1: f64, sd1: f64, n1: f64, m2: f64, sd2: f64, n2: f64) -> f64 {
    let sp = (((n1 - 1.0) * sd1.powi(2) + (n2 - 1.0) * sd2.powi(2)) / (n1 + n2 - 2.0)).sqrt();
    if sp == 0.0 {
        0.0
    } else {
        (m1 - m2) / sp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_t_reference_values() {
        // t(10)=2.228 -> two-sided p = 0.05
        let p = t_two_sided_p(2.228, 10.0).unwrap();
        assert!((p - 0.05).abs() < 0.001, "p={p}");
    }

    #[test]
    fn known_f_and_chi2() {
        // F(2,57) = 3.16 -> p ≈ .050
        let p = f_sf(3.16, 2.0, 57.0).unwrap();
        assert!((p - 0.050).abs() < 0.005, "p={p}");
        // chi2(1)=3.841 -> p = .05
        let p = chi2_sf(3.841, 1.0).unwrap();
        assert!((p - 0.05).abs() < 0.001, "p={p}");
    }

    #[test]
    fn normal_roundtrip() {
        let z = normal_quantile(0.975);
        assert!((z - 1.959964).abs() < 1e-4);
        assert!((normal_cdf(z) - 0.975).abs() < 1e-9);
    }
}
