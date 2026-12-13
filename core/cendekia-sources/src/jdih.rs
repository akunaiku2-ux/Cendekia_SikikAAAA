//! JDIH (Jaringan Dokumentasi dan Informasi Hukum): deep links plus OAI/RSS when a
//! regional JDIH publishes a feed. No scraping of HTML search pages.

use async_trait::async_trait;

use crate::ctx::Ctx;
use crate::error::Result;
use crate::model::{Kind, OaStatus, Record};
use crate::provider::{Cap, Caps, Provider, Query, GOV};

pub const NATIONAL: &str = "https://jdihn.go.id";
/// Regional JDIH OAI endpoints verified to expose OAI-PMH (documented in SOURCES.md).
pub const REGIONAL_OAI: &[(&str, &str)] = &[];

pub struct Jdih;

/// Build a deep-link search URL on the national portal (Custom Tabs).
pub fn search_link(text: &str) -> String {
    format!(
        "{NATIONAL}/pencarian?q={}",
        percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC)
    )
}

#[async_trait]
impl Provider for Jdih {
    fn id(&self) -> &'static str {
        "jdih"
    }
    fn kinds(&self) -> &'static [Kind] {
        GOV
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>> {
        let mut out = Vec::new();
        for (name, base) in REGIONAL_OAI {
            if let Ok(mut recs) =
                crate::oai::harvest_search(ctx, "jdih", base, &q.full_text(), 10, "oai_dc").await
            {
                for r in &mut recs {
                    r.kind = Kind::Gov;
                    r.venue = Some(name.to_string());
                }
                out.extend(recs);
            }
        }
        let mut r = Record::new(
            "jdih",
            Kind::Gov,
            format!("Cari regulasi di JDIH Nasional: {}", q.full_text()),
        );
        r.urls.push(search_link(&q.full_text()));
        r.venue = Some("JDIH Nasional (tautan resmi)".into());
        r.abstract_ = Some(
            "JDIH nasional dan daerah tidak menyediakan API pencarian publik yang terverifikasi; \
             pencarian dan unduhan dilakukan pada situs resmi."
                .into(),
        );
        r.oa_status = OaStatus::Diamond;
        if !q.full_text().trim().is_empty() {
            out.insert(0, r);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn builds_encoded_link() {
        assert!(search_link("perda aceh 2020").contains("perda%20aceh%202020"));
    }
}
