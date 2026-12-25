//! GRIM (Granularity-Related Inconsistency of Means): a reported mean of integer
//! data with N items is only possible if mean*N rounds to an integer.

#[derive(Debug, Clone)]
pub struct GrimItem {
    pub mean: f64,
    pub n: u32,
    pub decimals: usize,
    pub possible: bool,
    pub nearest_valid: Vec<f64>,
}

/// Check one reported mean. `decimals` is the number of decimals as reported.
pub fn check_mean(mean: f64, n: u32, decimals: usize) -> GrimItem {
    if n == 0 {
        return GrimItem {
            mean,
            n,
            decimals,
            possible: false,
            nearest_valid: vec![],
        };
    }
    let nf = n as f64;
    let product = mean * nf;
    let rounded = product.round();
    let tolerance = 0.5 * 10f64.powi(-(decimals as i32)) * nf;
    let possible = (product - rounded).abs() <= tolerance + 1e-9;
    let mut nearest = Vec::new();
    if !possible {
        let below = (product.floor()) / nf;
        let above = (product.ceil()) / nf;
        nearest.push(round_to(below, decimals));
        nearest.push(round_to(above, decimals));
    }
    GrimItem {
        mean,
        n,
        decimals,
        possible,
        nearest_valid: nearest,
    }
}

fn round_to(v: f64, decimals: usize) -> f64 {
    let f = 10f64.powi(decimals as i32);
    (v * f).round() / f
}

#[derive(Debug, Clone, Default)]
pub struct GrimReport {
    pub items: Vec<GrimItem>,
    pub inconsistent: usize,
}

/// Scan text for "M = 3.25, N = 40" style patterns.
pub fn check_text(text: &str) -> GrimReport {
    let mut report = GrimReport::default();
    let mut rest = text;
    while let Some(i) = rest
        .find("M = ")
        .or_else(|| rest.find("M="))
        .or_else(|| rest.find("mean = "))
    {
        let raw_seg = &rest[i..];
        let clause_end = raw_seg
            .find([';', '\n', ')'])
            .unwrap_or(raw_seg.len())
            .min(raw_seg.find(". ").unwrap_or(raw_seg.len()))
            .min(64);
        let mut end = clause_end.min(raw_seg.len());
        while end > 0 && !raw_seg.is_char_boundary(end) {
            end -= 1;
        }
        let seg = &raw_seg[..end];
        let mean: Option<(f64, usize)> = seg.find('=').and_then(|eq| {
            let after = seg[eq + 1..].trim();
            // Stop at the first character that cannot belong to the number: the comma
            // separating "M = 3.22, N = 3" must not become a decimal point.
            let num_str: String = after
                .trim_start()
                .chars()
                .enumerate()
                .take_while(|(i, c)| c.is_ascii_digit() || (*c == '.' && *i > 0))
                .map(|(_, c)| c)
                .collect();
            let norm = num_str;
            let decimals = norm.split('.').nth(1).map(|d| d.len()).unwrap_or(0);
            norm.parse::<f64>().ok().map(|v| (v, decimals))
        });
        let n_opt = seg
            .find("N = ")
            .or_else(|| seg.find("n = "))
            .or_else(|| seg.find("N="))
            .and_then(|j| {
                let after = &seg[j + 3..];
                let digits: String = after
                    .trim_start_matches([' ', '='])
                    .trim_start()
                    .trim_matches('=')
                    .trim()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                digits.parse::<u32>().ok()
            });
        if let (Some((m, dec)), Some(n)) = (mean, n_opt) {
            let item = check_mean(m, n, dec);
            report.inconsistent += usize::from(!item.possible);
            report.items.push(item);
        }
        rest = &raw_seg[1..];
        if rest.is_empty() {
            break;
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn possible_mean_for_integers() {
        // mean 3.25 with N=40 -> 130 exactly
        assert!(check_mean(3.25, 40, 2).possible);
        // 3.23 * 40 = 129.2 is still on the grid (129/40 = 3.225 rounds to 3.23)
        assert!(check_mean(3.23, 40, 2).possible);
        // 3.22 * 3 = 9.66: no integer sum over 3 items rounds to 3.22
        let item = check_mean(3.22, 3, 2);
        assert!(!item.possible);
        assert!(!item.nearest_valid.is_empty());
    }

    #[test]
    fn n_of_five_grid() {
        assert!(check_mean(3.2, 5, 1).possible);
        assert!(!check_mean(3.3, 5, 1).possible);
    }

    #[test]
    fn scans_text() {
        let r = check_text("Scores were high (M = 3.22, N = 3) in the treatment group.");
        assert_eq!(r.inconsistent, 1);
    }

    #[test]
    fn does_not_cross_sentence_boundary() {
        let r = check_text("Group A had M = 3.22. Later Group B had N = 3.");
        assert!(r.items.is_empty());
    }
}
