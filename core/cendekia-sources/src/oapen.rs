//! OAPEN Library: OAI-PMH catalogue of open access books.

use async_trait::async_trait;

use crate::ctx::Ctx;
use crate::error::Result;
use crate::model::Kind;
use crate::provider::{Cap, Caps, Ident, Provider, Query, BOOK};

pub const OAI_ENDPOINT: &str = "https://library.oapen.org/oai/request";

pub struct Oapen;

#[async_trait]
impl Provider for Oapen {
    fn id(&self) -> &'static str {
        "oapen"
    }
    fn kinds(&self) -> &'static [Kind] {
        BOOK
    }
    fn capabilities(&self) -> Caps {
        &[Cap::Search]
    }
    async fn search(&self, q: &Query, ctx: &Ctx) -> Result<Vec<crate::model::Record>> {
        crate::oai::harvest_search(
            ctx,
            "oapen",
            OAI_ENDPOINT,
            &q.full_text(),
            q.page_size.clamp(1, 25),
            "oai_dc",
        )
        .await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<crate::model::Record>> {
        crate::oai::get_record_by_title(ctx, "oapen", OAI_ENDPOINT, id).await
    }
}
