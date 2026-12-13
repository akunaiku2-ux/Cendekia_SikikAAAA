//! F47 test chooser: a small decision tree over user answers, returning the recommended
//! test, its assumptions to check, APA reporting template and interpretation notes.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Purpose {
    CompareGroups,
    Relationship,
    Prediction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scale {
    Numeric,
    Categorical,
    Ordinal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Groups {
    TwoIndependent,
    TwoPaired,
    MoreThanTwo,
    #[default]
    None,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Answers {
    pub purpose: Option<Purpose>,
    pub dependent_scale: Option<Scale>,
    pub independent_scale: Option<Scale>,
    pub groups: Groups,
    pub paired: bool,
    pub normality_ok: Option<bool>,
    pub n_per_group: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub main_test: String,
    pub alternative_test: Option<String>,
    pub assumptions: Vec<String>,
    pub report_template: String,
    pub interpretation: String,
    pub analysis_hint: Option<String>,
}

fn reco(
    main: &str,
    alt: Option<&str>,
    assumptions: &[&str],
    template: &str,
    interpretation: &str,
    hint: Option<&str>,
) -> Recommendation {
    Recommendation {
        main_test: main.into(),
        alternative_test: alt.map(|s| s.into()),
        assumptions: assumptions.iter().map(|s| s.to_string()).collect(),
        report_template: template.into(),
        interpretation: interpretation.into(),
        analysis_hint: hint.map(|s| s.into()),
    }
}

pub fn recommend(a: &Answers) -> Recommendation {
    let paired = a.paired;
    let normality = a.normality_ok.unwrap_or(true);
    match a.purpose {
        Some(Purpose::CompareGroups) => match a.groups {
            Groups::TwoIndependent | Groups::TwoPaired => {
                if normality {
                    if paired {
                        reco(
                            "Uji-t berpasangan (paired samples t-test)",
                            None,
                            &["Perbedaan berpasangan berdistribusi normal", "Data berpasangan (subjek sama / pre-post)"],
                            "t(df) = ..., p = ...; M_diff = ..., 95% CI [...]",
                            "p < 0,05 → ada perbedaan rata-rata sebelum-sesudah; sertakan selisih rata-rata dan CI.",
                            Some("Buka Analisis CSV dan pilih uji-t berpasangan (kolom sebelum, sesudah)."),
                        )
                    } else {
                        reco(
                            "Uji-t independen (Welch)",
                            Some("Mann-Whitney U"),
                            &["Dua kelompok independen", "Normalitas per kelompok (Shapiro-Wilk)", "Homogenitas varians (Levene); Welch tidak memerlukannya"],
                            "t(df) = ..., p = ...; M1 = ..., SD1 = ..., M2 = ..., SD2 = ..., Cohen's d = ...",
                            "p < 0,05 → rata-rata dua kelompok berbeda; laporkan d sebagai besar efek.",
                            Some("Buka Analisis CSV dan pilih uji-t independen dengan kolom kelompok dan nilai."),
                        )
                    }
                } else if paired {
                    reco(
                        "Wilcoxon signed-rank test",
                        None,
                        &[
                            "Data berpasangan",
                            "Distribusi selisih tidak normal atau data ordinal",
                        ],
                        "Z = ..., p = ...; median selisih = ...",
                        "p < 0,05 → median selisih berbeda dari nol (ranks).",
                        None,
                    )
                } else {
                    reco(
                        "Mann-Whitney U",
                        None,
                        &[
                            "Dua kelompok independen",
                            "Skala ordinal atau normalitas tidak terpenuhi",
                        ],
                        "U = ..., Z = ..., p = ...; median grup = ...",
                        "p < 0,05 → distribusi dua kelompok berbeda.",
                        None,
                    )
                }
            }
            Groups::MoreThanTwo => {
                if normality {
                    reco(
                        "ANOVA satu arah",
                        Some("Kruskal-Wallis H"),
                        &["≥3 kelompok independen", "Normalitas per kelompok", "Homogenitas varians (Levene)", "Independensi observasi"],
                        "F(df1, df2) = ..., p = ..., η² = ...; lanjutkan post-hoc Tukey HSD bila signifikan",
                        "p < 0,05 → minimal satu rata-rata berbeda; tentukan kelompoknya lewat post-hoc.",
                        Some("Buka Analisis CSV dan pilih ANOVA satu arah."),
                    )
                } else {
                    reco(
                        "Kruskal-Wallis H",
                        None,
                        &["≥3 kelompok independen", "Ordinal atau tidak normal"],
                        "H(df) = ..., p = ...; median per kelompok = ...",
                        "p < 0,05 → minimal satu kelompok berbeda; uji lanjut Dunn dengan koreksi Bonferroni.",
                        None,
                    )
                }
            }
            Groups::None => reco(
                "Tentukan dulu jumlah kelompok pada kuesioner pemilih uji",
                None,
                &[],
                "",
                "",
                None,
            ),
        },
        Some(Purpose::Relationship) => {
            let numeric = a.dependent_scale == Some(Scale::Numeric)
                && a.independent_scale == Some(Scale::Numeric);
            if numeric {
                if normality {
                    reco(
                        "Korelasi Pearson",
                        Some("Korelasi Spearman"),
                        &[
                            "Dua variabel interval/rasio",
                            "Hubungan linear",
                            "Normalitas bivariat",
                            "Tidak ada outlier ekstrem",
                        ],
                        "r(df) = ..., p = ...; r² = ...",
                        "|r| < 0,3 lemah, 0,3–0,7 sedang, > 0,7 kuat; tanda menunjukkan arah.",
                        Some("Analisis CSV → matriks korelasi Pearson."),
                    )
                } else {
                    reco(
                        "Korelasi Spearman (rho)",
                        None,
                        &["Data ordinal atau tidak normal", "Hubungan monotonik"],
                        "rs = ..., p = ...",
                        "rs menunjukkan kekuatan hubungan peringkat.",
                        Some("Analisis CSV → matriks korelasi Spearman."),
                    )
                }
            } else {
                reco(
                    "Chi-square test of independence (atau Fisher exact bila sel < 5)",
                    None,
                    &[
                        "Dua variabel kategorik independen",
                        "Frekuensi harapan ≥ 5 per sel",
                    ],
                    "χ²(df, N = ...) = ..., p = ..., φ/Cramér's V = ...",
                    "p < 0,05 → asosiasi antarkategori; laporkan ukuran efek.",
                    Some("Analisis CSV → tabulasi dan chi-square."),
                )
            }
        }
        Some(Purpose::Prediction) => {
            if a.dependent_scale == Some(Scale::Numeric)
                && a.independent_scale == Some(Scale::Numeric)
            {
                reco(
                    "Regresi linear sederhana (OLS)",
                    None,
                    &[
                        "Linearitas",
                        "Normalitas residual",
                        "Homoskedastisitas",
                        "Tidak ada multikolinearitas (berganda)",
                    ],
                    "F(df1, df2) = ..., p = ..., R² = ...; β = ..., t = ..., p = ...",
                    "R² = proporsi varians terjelaskan; koefisien β = perubahan Y per satu unit X.",
                    Some("Analisis CSV → regresi OLS."),
                )
            } else if a.dependent_scale == Some(Scale::Numeric) {
                reco(
                    "ANOVA satu arah (prediktor kategorik)",
                    Some("Kruskal-Wallis H"),
                    &["Prediktor kategorik ≥2 level", "Normalitas per kelompok"],
                    "F(df1, df2) = ..., p = ..., η² = ...",
                    "Bandingkan rata-rata kategori; uji post-hoc untuk arah perbedaan.",
                    Some("Analisis CSV → ANOVA satu arah."),
                )
            } else {
                reco(
                    "Regresi logistik (kategorik sebagai outcome)",
                    None,
                    &[
                        "Outcome biner",
                        "Observasi independen",
                        "Sampel cukup besar",
                    ],
                    "χ²omnibus = ..., p = ...; OR = ..., 95% CI [...]",
                    "OR > 1 → peluang lebih tinggi; laporkan CI.",
                    None,
                )
            }
        }
        None => reco("Lengkapi pertanyaan pemilih uji", None, &[], "", "", None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_group_numeric_normal_gets_ttest() {
        let a = Answers {
            purpose: Some(Purpose::CompareGroups),
            groups: Groups::TwoIndependent,
            normality_ok: Some(true),
            dependent_scale: Some(Scale::Numeric),
            ..Default::default()
        };
        assert!(recommend(&a).main_test.contains("Uji-t"));
    }

    #[test]
    fn three_groups_non_normal_gets_kruskal() {
        let a = Answers {
            purpose: Some(Purpose::CompareGroups),
            groups: Groups::MoreThanTwo,
            normality_ok: Some(false),
            ..Default::default()
        };
        assert!(recommend(&a).main_test.contains("Kruskal"));
    }

    #[test]
    fn relationship_categorical_gets_chi2() {
        let a = Answers {
            purpose: Some(Purpose::Relationship),
            dependent_scale: Some(Scale::Categorical),
            independent_scale: Some(Scale::Categorical),
            ..Default::default()
        };
        assert!(recommend(&a).main_test.contains("Chi-square"));
    }

    #[test]
    fn prediction_numeric_gets_regression() {
        let a = Answers {
            purpose: Some(Purpose::Prediction),
            dependent_scale: Some(Scale::Numeric),
            independent_scale: Some(Scale::Numeric),
            ..Default::default()
        };
        assert!(recommend(&a).main_test.contains("Regresi"));
    }
}
