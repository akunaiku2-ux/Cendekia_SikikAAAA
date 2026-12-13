//! License identification and plain-language reuse notes (F12).
//! The single place mapping license URLs/identifiers to short Indonesian labels.

/// Normalize a license URL or free identifier into a short stable id.
pub fn license_id_from_url(url: &str) -> String {
    let s = url.to_ascii_lowercase();
    let no_ver = s.split("/legalcode").next().unwrap_or(&s).to_string();
    let no_ver = no_ver.trim_end_matches('/').to_string();
    if no_ver.contains("/publicdomain/zero") {
        return "cc0-1.0".to_string();
    }
    let id = no_ver.rsplit('/').next().unwrap_or(&no_ver).to_string();
    match id.as_str() {
        "by" | "by-4.0" => "cc-by-4.0".into(),
        "by-sa" | "by-sa-4.0" => "cc-by-sa-4.0".into(),
        "by-nc" | "by-nc-4.0" => "cc-by-nc-4.0".into(),
        "by-nd" | "by-nd-4.0" => "cc-by-nd-4.0".into(),
        "by-nc-sa" => "cc-by-nc-sa-4.0".into(),
        "by-nc-nd" => "cc-by-nc-nd-4.0".into(),
        "publicdomain/zero" | "zero" | "cc0" | "cc0-1.0" => "cc0-1.0".into(),
        "publicdomain" => "public-domain".into(),
        _ => {
            if s.contains("creativecommons.org/licenses") {
                let segs: Vec<&str> = s.split('/').collect();
                if let Some(idx) = segs.iter().position(|x| *x == "licenses") {
                    return format!(
                        "cc-{}-{}",
                        segs.get(idx + 1).unwrap_or(&""),
                        segs.get(idx + 2).unwrap_or(&"")
                    );
                }
            }
            if s.is_empty() {
                "unknown".into()
            } else if s.contains("springer") || s.contains("elsevier") {
                "publisher".into()
            } else {
                id
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenseClass {
    Open,
    OpenNoCommercial,
    NoDerivatives,
    PublicDomain,
    Publisher,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct LicenseInfo {
    pub id: String,
    pub short_id: &'static str,
    pub class: LicenseClass,
    pub can_share: bool,
    pub needs_attribution: bool,
    pub note_id: &'static str,
}

/// Full description in the UI language (id/en chosen by caller).
pub fn describe(run_id: &str, english: bool) -> LicenseInfo {
    let id = license_id_from_url(run_id);
    let (short_id, class, can_share, needs_attribution, note_id) = match id.as_str() {
        "cc-by-4.0" => ("CC BY 4.0", LicenseClass::Open, true, true, "license_cc_by"),
        "cc-by-sa-4.0" => (
            "CC BY-SA 4.0",
            LicenseClass::Open,
            true,
            true,
            "license_cc_by_sa",
        ),
        "cc-by-nc-4.0" => (
            "CC BY-NC 4.0",
            LicenseClass::OpenNoCommercial,
            true,
            true,
            "license_cc_by_nc",
        ),
        "cc-by-nd-4.0" => (
            "CC BY-ND 4.0",
            LicenseClass::NoDerivatives,
            false,
            true,
            "license_cc_by_nd",
        ),
        "cc-by-nc-sa-4.0" => (
            "CC BY-NC-SA 4.0",
            LicenseClass::OpenNoCommercial,
            true,
            true,
            "license_cc_by_nc_sa",
        ),
        "cc-by-nc-nd-4.0" => (
            "CC BY-NC-ND 4.0",
            LicenseClass::NoDerivatives,
            false,
            true,
            "license_cc_by_nc_nd",
        ),
        "cc0-1.0" => (
            "CC0 1.0",
            LicenseClass::PublicDomain,
            true,
            false,
            "license_cc0",
        ),
        "public-domain" => (
            "Public domain",
            LicenseClass::PublicDomain,
            true,
            false,
            "license_pd",
        ),
        "publisher" => (
            "Publisher license",
            LicenseClass::Publisher,
            false,
            true,
            "license_publisher",
        ),
        _ => (
            "Unknown",
            LicenseClass::Unknown,
            false,
            false,
            "license_unknown",
        ),
    };
    let _ = english;
    LicenseInfo {
        id,
        short_id,
        class,
        can_share,
        needs_attribution,
        note_id,
    }
}

/// Flip "Family, Given" creator strings to "Given Family" when a single comma is present.
pub fn normalize_creator(name: &str) -> String {
    match name.matches(',').count() {
        1 => {
            let (fam, given) = name.split_once(',').unwrap_or((name, ""));
            format!("{} {}", given.trim(), fam.trim())
                .trim()
                .to_string()
        }
        _ => name.trim().to_string(),
    }
}

/// One-line attribution string for reuse (F12).
pub fn attribution_line(title: &str, authors: &str, source: &str, license_url: &str) -> String {
    let lic = describe(license_url, false);
    format!(
        "“{title}” oleh {authors}. {source}. Lisensi: {} ({}).",
        lic.short_id,
        match lic.class {
            LicenseClass::Open => "boleh dipakai dengan atribusi",
            LicenseClass::OpenNoCommercial => "boleh dipakai nonkomersial dengan atribusi",
            LicenseClass::NoDerivatives => "boleh dibagikan tanpa perubahan, dengan atribusi",
            LicenseClass::PublicDomain => "milik publik",
            LicenseClass::Publisher => "ikuti ketentuan penerbit",
            LicenseClass::Unknown => "tidak diketahui",
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_cc_urls() {
        assert_eq!(
            license_id_from_url("https://creativecommons.org/licenses/by/4.0/"),
            "cc-by-4.0"
        );
        assert_eq!(
            license_id_from_url("https://creativecommons.org/publicdomain/zero/1.0/"),
            "cc0-1.0"
        );
        assert_eq!(
            license_id_from_url("https://example.org/license"),
            "license"
        );
    }

    #[test]
    fn describes_reuse() {
        let d = describe("https://creativecommons.org/licenses/by-nc/4.0/", false);
        assert_eq!(d.class, LicenseClass::OpenNoCommercial);
        assert!(d.needs_attribution);
    }
}
