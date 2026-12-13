//! DOAB (Directory of Open Access Books): OAI-PMH based; searched via the official
//! DOAB OAI endpoint using oai_dc. One module, tolerant parsing.

use async_trait::async_trait;

use crate::ctx::Ctx;
use crate::error::Result;
use crate::model::Kind;
use crate::provider::{Cap, Caps, Ident, Provider, Query, BOOK};

pub const OAI_ENDPOINT: &str = "https://directory.doabooks.org/oai/request";

pub struct Doab;

#[async_trait]
impl Provider for Doab {
    fn id(&self) -> &'static str {
        "doab"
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
            "doab",
            OAI_ENDPOINT,
            &q.full_text(),
            q.page_size.clamp(1, 25),
            "oai_dc",
        )
        .await
    }
    async fn lookup(&self, id: &Ident, ctx: &Ctx) -> Result<Option<crate::model::Record>> {
        crate::oai::get_record_by_title(ctx, "doab", OAI_ENDPOINT, id).await
    }
}
