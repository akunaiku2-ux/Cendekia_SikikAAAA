//! The `Provider` trait: one file per source, registered in one line. No giant match.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::ctx::Ctx;
use crate::error::Result;
use crate::model::{Kind, Record};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Cap {
    Search,
    LookupById,
    Citations,
    OaLocations,
    CitationContexts,
    FullText,
    GroupBy,
    Funders,
}

pub type Caps = &'static [Cap];

/// Query normalised once by the search engine; providers translate it into their syntax.
#[derive(Debug, Clone, Default)]
pub struct Query {
    /// Free text terms (already language-expanded if the provider matches that language).
    pub terms: String,
    /// Exact phrases the user put in double quotes.
    pub phrases: Vec<String>,
    pub kinds: Vec<Kind>,
    pub year_from: Option<i32>,
    pub year_to: Option<i32>,
    pub only_oa: bool,
    pub lang: Option<String>,
    /// Provider-specific sub-mode, e.g. "provinces" for BPS or "theses" for OAI.
    pub mode: Option<String>,
    /// Free-form filter bag (region code, set spec, campus…), provider-defined.
    pub filters: Vec<(String, String)>,
    pub page: u32,
    pub page_size: u32,
}

impl Query {
    pub fn filter(&self, key: &str) -> Option<&str> {
        self.filters
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    pub fn full_text(&self) -> String {
        let mut s = self.terms.clone();
        for p in &self.phrases {
            s.push_str(" \"");
            s.push_str(p);
            s.push('"');
        }
        s.trim().to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderState {
    Loading,
    Ok,
    Error,
    Timeout,
    Disabled,
    KeyMissing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusEvent {
    pub provider: String,
    pub state: ProviderState,
    pub count: u32,
    pub message: Option<String>,
}

/// Identifiers usable for a direct lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ident {
    Doi(String),
    Isbn(String),
    Arxiv(String),
    Pmid(String),
    OpenAlex(String),
    Issn(String),
    Url(String),
    Local(String),
}

#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> &'static str;
    fn kinds(&self) -> &'static [Kind];
    fn capabilities(&self) -> Caps;
    /// False when the provider needs a user key that is not configured.
    fn ready(&self, ctx: &Ctx) -> bool {
        let _ = ctx;
        true
    }
    /// Human-readable reason when `ready` is false.
    fn key_service(&self) -> Option<&'static str> {
        None
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<Record>>;
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<Record>> {
        let _ = (id, ctx);
        Ok(None)
    }
}

/// Provider descriptors for the Settings screen (toggle list, capability chips).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInfo {
    pub id: String,
    pub kinds: Vec<String>,
    pub needs_key: Option<String>,
    pub ready: bool,
}

/// Convenience: empty kinds table used by sources that serve one kind.
pub const ARTICLE: &[Kind] = &[Kind::Article];
pub const BOOK: &[Kind] = &[Kind::Book];
pub const DATASET: &[Kind] = &[Kind::Dataset];
pub const THESIS: &[Kind] = &[Kind::Thesis];
pub const GOV: &[Kind] = &[Kind::Gov];
pub const ASSORTED: &[Kind] = &[
    Kind::Article,
    Kind::Book,
    Kind::Dataset,
    Kind::Thesis,
    Kind::ConferencePaper,
    Kind::Preprint,
];
