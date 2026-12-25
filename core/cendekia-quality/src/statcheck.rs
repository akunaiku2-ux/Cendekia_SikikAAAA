//! statcheck-style recomputation (F20): APA-reported test statistics are re-derived from
//! their reported test statistic and df, compared with rounding tolerance, and checked
//! for decision errors. Output is an indication for manual review, not a verdict.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StatKind {
    T { df: f64, one_tailed: bool },
    F { df1: f64, df2: f64 },
    Chi2 { df: f64 },
    R { df: f64, n: Option<f64> },
    Z,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub raw: String,
    pub kind: String,
    pub reported_p: String,
    pub reported_p_value: Option<f64>,
    pub reported_relation: char,
    pub computed_p: f64,
    pub consistent: bool,
    pub decision_error: bool,
    pub df: Option<f64>,
    pub statistic: f64,
}

#[derive(Debug, Clone, Default)]
pub struct StatcheckReport {
    pub findings: Vec<Finding>,
    pub checked: usize,
    pub inconsistencies: usize,
    pub decision_errors: usize,
}

fn t_p(t: f64, df: f64) -> f64 {
    // Two-tailed p for Student's t: I_{df/(df+t^2)}(df/2, 1/2).
    let df = df.max(1.0);
    let t2 = t * t;
    betainc_regularized(df / 2.0, 0.5, df / (df + t2)).clamp(0.0, 1.0)
}

fn f_p(f: f64, df1: f64, df2: f64) -> f64 {
    // Survival of F distribution = I_{df2/(df2+df1*f)}(df2/2, df1/2)
    let x = df2 / (df2 + df1 * f);
    (betainc_regularized(df2 / 2.0, df1 / 2.0, x)).clamp(0.0, 1.0)
}

/// Regularized incomplete beta via continued fraction (Numerical Recipes style).
pub fn betainc_regularized(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let lbeta = ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b);
    let front = (a * x.ln() + b * (1.0 - x).ln() - lbeta).exp() / a;
    if x < (a + 1.0) / (a + b + 2.0) {
        front * betacf(a, b, x)
    } else {
        1.0 - {
            let front2 = (b * (1.0 - x).ln() + a * x.ln() - lbeta).exp() / b;
            front2 * betacf(b, a, 1.0 - x)
        }
    }
}

fn betacf(a: f64, b: f64, x: f64) -> f64 {
    let max_iter = 200;
    let eps = 3e-14;
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < 1e-30 {
        d = 1e-30;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..=max_iter {
        let m = m as f64;
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < 1e-30 {
            d = 1e-30;
        }
        c = 1.0 + aa / c;
        if c.abs() < 1e-30 {
            c = 1e-30;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < 1e-30 {
            d = 1e-30;
        }
        c = 1.0 + aa / c;
        if c.abs() < 1e-30 {
            c = 1e-30;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < eps {
            break;
        }
    }
    h
}

/// Lanczos approximation of ln Γ(x).
pub fn ln_gamma(x: f64) -> f64 {
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return std::f64::consts::PI.ln()
            - (std::f64::consts::PI * x).sin().ln()
            - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = G[0];
    let t = x + 7.5;
    for (i, g) in G.iter().enumerate().skip(1) {
        a += g / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

fn chi2_p(x: f64, df: f64) -> f64 {
    // survival = Q(df/2, x/2)
    gamma_q(df / 2.0, x / 2.0)
}

fn gamma_q(a: f64, x: f64) -> f64 {
    if x < a + 1.0 {
        let mut sum = 1.0 / a;
        let mut term = sum;
        let mut n = a;
        for _ in 0..200 {
            n += 1.0;
            term *= x / n;
            sum += term;
            if term.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        1.0 - sum * (-x + a * x.ln() - ln_gamma(a)).exp()
    } else {
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / 1e-30;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..200 {
            let an = -i as f64 * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < 1e-30 {
                d = 1e-30;
            }
            c = b + an / c;
            if c.abs() < 1e-30 {
                c = 1e-30;
            }
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 1e-15 {
                break;
            }
        }
        h * (-x + a * x.ln() - ln_gamma(a)).exp()
    }
}

/// Parse a `p` value from text like "= .03", "< .001", "=0.5".
fn parse_p(s: &str) -> (Option<f64>, char) {
    let s = s.trim();
    let mut relation = '=';
    let mut rest = s;
    if let Some(r) = s.strip_prefix('<') {
        relation = '<';
        rest = r;
    } else if let Some(r) = s.strip_prefix('>') {
        relation = '>';
        rest = r;
    } else if let Some(r) = s.strip_prefix('=') {
        rest = r;
    }
    let cleaned = rest.trim().trim_start_matches('.').to_string();
    let num = if rest.trim().starts_with('.') {
        format!("0.{cleaned}")
    } else {
        rest.trim().to_string()
    };
    (num.parse().ok(), relation)
}

/// True when the character before `i` is a letter (so "Result t(20)…" still matches,
/// but a stray "p(" inside prose is not mistaken for a statistic).
fn is_word_prefix(chars: &[char], i: usize) -> bool {
    i > 0 && chars[i - 1].is_alphabetic()
}

fn number(s: &str) -> Option<f64> {
    let cleaned: String = s.trim().trim_end_matches(['.', ',']).to_string();
    cleaned.parse().ok()
}

/// Extract and check every recognizable APA statistic in `text`.
fn is_z_start(chars: &[char], i: usize) -> bool {
    !is_word_prefix(chars, i) && matches!(chars.get(i + 1), Some('(' | '=' | ' '))
}

pub fn check(text: &str) -> StatcheckReport {
    let mut report = StatcheckReport::default();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    // Simple scan for t(, F(, r(, χ2(/X2(, z= followed by values and p.
    while i < chars.len() {
        let start = i;
        let c = chars[i];
        let kind_opt = match c {
            't' if i + 1 < chars.len() && chars[i + 1] == '(' && !is_word_prefix(&chars, i) => {
                Some("t")
            }
            'F' if i + 1 < chars.len() && chars[i + 1] == '(' => Some("F"),
            'r' if i + 1 < chars.len() && chars[i + 1] == '(' && !is_word_prefix(&chars, i) => {
                Some("r")
            }
            'χ' | 'x' | 'X' => Some("chi2"),
            'z' if is_z_start(&chars, i) => Some("z"),
            _ => None,
        };
        let Some(kind) = kind_opt else {
            i += 1;
            continue;
        };
        // Collect a window ending at the next sentence boundary (max 48 chars).
        // Only a non-numeric '.' ends the window.
        let mut window_end = i;
        while window_end < chars.len() && window_end - i < 48 {
            let c = chars[window_end];
            // Numeric dots: "2.30" (digit before, digit after) and ".029" (leading dot,
            // as APA writes p values). Any other '.' ends the sentence.
            let numeric_dot = c == '.'
                && window_end + 1 < chars.len()
                && chars[window_end + 1].is_ascii_digit()
                && window_end > 0
                && (chars[window_end - 1].is_ascii_digit()
                    || matches!(chars[window_end - 1], ' ' | '='));
            if (c == '.' && !numeric_dot) || c == '\n' {
                break;
            }
            window_end += 1;
        }
        // Include the trailing period so p values like "= .03." parse.
        if window_end < chars.len() && chars[window_end] == '.' {
            window_end += 1;
        }
        let raw: String = chars[start..window_end].iter().collect();
        if let Some(f) = parse_one(kind, &raw) {
            report.checked += 1;
            if !f.consistent {
                report.inconsistencies += 1;
            }
            if f.decision_error {
                report.decision_errors += 1;
            }
            report.findings.push(f);
            i = window_end;
        } else {
            i += 1;
        }
    }
    report
}

fn parse_one(kind: &str, raw: &str) -> Option<Finding> {
    if !raw.contains('p') {
        return None;
    }
    // df/args inside the first parenthesis group (optional for z-tests)
    let (args, after) = if let Some(open) = raw.find('(') {
        let close_rel = raw[open..].find(')')?;
        let args_str = &raw[open + 1..open + close_rel];
        let args: Vec<f64> = args_str.split(',').filter_map(number).collect();
        (args, &raw[open + close_rel + 1..])
    } else if kind == "z" {
        (Vec::new(), raw.get(1..)?)
    } else {
        return None;
    };
    let eq = after.find('=')?;
    // Keep a sign, drop trailing punctuation, and stop before any following "p".
    let stat_part = after[eq + 1..]
        .trim()
        .trim_start_matches(['=', ' '])
        .split_whitespace()
        .next()?
        .trim_end_matches([',', ';']);
    let stat = number(stat_part)?;
    // p segment
    let p_idx = raw.rfind('p')?;
    let p_raw = raw[p_idx + 1..]
        .trim()
        .trim_matches(['.', ',', ' ', ')'])
        .to_string();
    let (p_val, relation) = parse_p(&p_raw);
    let p_val = p_val?;
    let (computed, df_out, one_tailed) = match kind {
        "t" => {
            let df = *args.first()?;
            (t_p(stat, df), Some(df), false)
        }
        "F" => {
            if args.len() < 2 {
                return None;
            }
            (f_p(stat, args[0], args[1]), Some(args[1]), false)
        }
        "chi2" => {
            let df = *args.first()?;
            (chi2_p(stat, df), Some(df), false)
        }
        "r" => {
            let df = *args.first()?;
            if stat.abs() >= 1.0 {
                return None;
            }
            let t = stat * (df / (1.0 - stat * stat)).sqrt();
            (t_p(t, df), Some(df), false)
        }
        "z" => (t_p(stat, 1_000_000.0), None, false),
        _ => return None,
    };
    let _ = one_tailed;
    let tolerance = if p_val < 0.001 { 0.001 } else { 0.005 };
    let consistent = (computed - p_val).abs() <= tolerance;
    // Decision error: reported significant-vs-not differs from computed at α=.05.
    let decision_error = if relation == '<' {
        false
    } else {
        (p_val < 0.05) != (computed < 0.05)
    };
    Some(Finding {
        raw: raw.to_string(),
        kind: kind.to_string(),
        reported_p: p_raw,
        reported_p_value: Some(p_val),
        reported_relation: relation,
        computed_p: computed,
        consistent,
        decision_error,
        df: df_out,
        statistic: stat,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_parentheseless_z_test() {
        let r = check("The difference was significant, z = 2.18, p = .029.");
        assert_eq!(r.checked, 1);
        assert_eq!(r.findings[0].kind, "z");
        assert!(r.findings[0].consistent);
    }

    #[test]
    fn detects_consistent_t_test() {
        // t(28) = 2.30 -> p ≈ .029
        let r = check("The effect was significant, t(28) = 2.30, p = .029.");
        assert_eq!(r.checked, 1);
        assert!(
            r.findings[0].consistent,
            "computed {}",
            r.findings[0].computed_p
        );
    }

    #[test]
    fn detects_inconsistent_t_test() {
        let r = check("Result t(20) = 1.20, p = .001.");
        assert_eq!(r.inconsistencies, 1);
    }

    #[test]
    fn detects_decision_error() {
        // t(10)=1.0 -> p≈.34 but reported p=.01 -> decision error
        let r = check("t(10) = 1.00, p = .01");
        assert!(r.findings[0].decision_error);
    }

    #[test]
    fn chi2_and_f_parse() {
        // χ2(1)=3.84 -> p≈.05
        let r = check("χ2(1) = 3.84, p = .05");
        assert_eq!(r.checked, 1);
        assert!(r.findings[0].consistent);
        let r2 = check("F(2, 57) = 3.16, p = .050");
        assert_eq!(r2.checked, 1);
    }
}
