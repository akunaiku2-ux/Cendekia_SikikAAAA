//! ORCID Public API: only data its owner has made public. Used by F32/F35.

use crate::util::str_at;
use async_trait::async_trait;
use serde_json::Value;

use crate::ctx::{fetch, Ctx};
use crate::error::Result;
use crate::model::Kind;
use crate::provider::{Cap, Caps, Ident, Provider, Query, ASSORTED};

pub const BASE: &str = "https://pub.orcid.org/v3.0";

pub struct Orcid;

#[derive(Debug, Clone, Default)]
pub struct OrcidPerson {
    pub orcid: String,
    pub given: Option<String>,
    pub family: Option<String>,
    pub biography: Option<String>,
    pub public_email: Option<String>,
    pub works: Vec<(String, Option<String>)>,
    pub country: Option<String>,
}

pub async fn person(ctx: &Ctx, orcid: &str) -> Result<Option<OrcidPerson>> {
    let url = format!("{BASE}/{orcid}/person");
    let bytes = match fetch(
        ctx,
        &url,
        crate::cache::TTL_STATS,
        &[("Accept", "application/json")],
    )
    .await
    {
        Ok(b) => b,
        Err(_) => return Ok(None),
    };
    let v: Value = serde_json::from_slice(&bytes)?;
    let mut p = OrcidPerson {
        orcid: orcid.to_string(),
        ..Default::default()
    };
    p.given = str_at(&v, &["name", "given-names", "value"]).map(|s| s.to_string());
    p.family = str_at(&v, &["name", "family-name", "value"]).map(|s| s.to_string());
    p.biography = str_at(&v, &["biography", "content"]).map(|s| s.to_string());
    p.public_email = v
        .get("emails")
        .and_then(|e| e.get("email"))
        .and_then(|x| x.as_array())
        .and_then(|a| a.first())
        .and_then(|m| str_at(m, &["email"]))
        .map(|s| s.to_string());
    p.country =
        str_at(&v, &["addresses", "address", "0", "country", "value"]).map(|s| s.to_string());
    let works_url = format!("{BASE}/{orcid}/works");
    if let Ok(wb) = fetch(
        ctx,
        &works_url,
        crate::cache::TTL_STATS,
        &[("Accept", "application/json")],
    )
    .await
    {
        if let Ok(wv) = serde_json::from_slice::<Value>(&wb) {
            if let Some(groups) = wv.get("group").and_then(|x| x.as_array()) {
                for g in groups.iter().take(20) {
                    let summary = g
                        .get("work-summary")
                        .and_then(|x| x.as_array())
                        .and_then(|a| a.first());
                    if let Some(s) = summary {
                        let title = str_at(s, &["title", "title", "value"])
                            .unwrap_or("")
                            .to_string();
                        let year = str_at(s, &["publication-date", "year", "value"])
                            .map(|y| y.to_string());
                        if !title.is_empty() {
                            p.works.push((title, year));
                        }
                    }
                }
            }
        }
    }
    Ok(Some(p))
}

pub fn display_name(p: &OrcidPerson) -> String {
    format!(
        "{} {}",
        p.given.clone().unwrap_or_default(),
        p.family.clone().unwrap_or_default()
    )
    .trim()
    .to_string()
}

#[async_trait]
impl Provider for Orcid {
    fn id(&self) -> &'static str {
        "orcid"
    }
    fn kinds(&self) -> &'static [Kind] {
        ASSORTED
    }
    fn capabilities(&self) -> Caps {
        &[Cap::LookupById]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<crate::model::Record>> {
        let _ = (q, ctx);
        Ok(vec![])
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<crate::model::Record>> {
        match id {
            Ident::Local(o) if o.contains('-') => match person(ctx, o).await? {
                Some(p) => {
                    let mut r = crate::model::Record::new("orcid", Kind::Other, display_name(&p));
                    r.urls.push(format!("https://orcid.org/{}", p.orcid));
                    r.abstract_ = p.biography;
                    Ok(Some(r))
                }
                None => Ok(None),
            },
            _ => Ok(None),
        }
    }
}
