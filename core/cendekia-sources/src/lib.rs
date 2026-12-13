//! Cendekia federated sources: HTTP client, cache, rate limits, and one module per provider.

pub mod cache;
pub mod ctx;
pub mod error;
pub mod http;
pub mod license;
pub mod limits;
pub mod model;
pub mod normalize;
pub mod provider;
pub mod rss;
pub mod util;

pub mod arxiv;
pub mod bps;
pub mod core_api;
pub mod crossref;
pub mod datacite;
pub mod datagoid;
pub mod dataverse;
pub mod doab;
pub mod doaj;
pub mod europe_pmc;
pub mod google_books;
pub mod gutenberg;
pub mod internet_archive;
pub mod jdih;
pub mod katadata;
pub mod oai;
pub mod oapen;
pub mod open_access_button;
pub mod openalex;
pub mod openlibrary;
pub mod openreview;
pub mod orcid;
pub mod osf;
pub mod semantic_scholar;
pub mod unpaywall;
pub mod wayback;
pub mod wikimedia;
pub mod worldbank;
pub mod zenodo;

use std::sync::Arc;

use provider::Provider;

/// Registry: each provider appears exactly once. Adding a source = module + this line.
pub fn registry() -> Vec<Arc<dyn Provider>> {
    vec![
        Arc::new(openalex::OpenAlex),
        Arc::new(crossref::Crossref),
        Arc::new(semantic_scholar::SemanticScholar),
        Arc::new(core_api::CoreApi),
        Arc::new(doaj::Doaj),
        Arc::new(europe_pmc::EuropePmc),
        Arc::new(arxiv::Arxiv),
        Arc::new(openreview::OpenReview),
        Arc::new(unpaywall::Unpaywall),
        Arc::new(open_access_button::OpenAccessButton),
        Arc::new(openlibrary::OpenLibrary),
        Arc::new(internet_archive::InternetArchive),
        Arc::new(doab::Doab),
        Arc::new(oapen::Oapen),
        Arc::new(gutenberg::Gutenberg),
        Arc::new(google_books::GoogleBooks),
        Arc::new(worldbank::WorldBank),
        Arc::new(bps::Bps),
        Arc::new(datagoid::DataGoId),
        Arc::new(zenodo::Zenodo),
        Arc::new(datacite::DataCite),
        Arc::new(dataverse::Dataverse),
        Arc::new(osf::Osf),
        Arc::new(oai::OaiHarvester::new()),
        Arc::new(wikimedia::Wikipedia),
        Arc::new(wikimedia::Wikidata),
        Arc::new(wayback::Wayback),
        Arc::new(orcid::Orcid),
        Arc::new(jdih::Jdih),
        Arc::new(katadata::Katadata),
    ]
}

/// Provider ids in a stable display order used by the UI.
pub const ORDER: &[&str] = &[
    "openalex",
    "crossref",
    "semantic_scholar",
    "europe_pmc",
    "doaj",
    "arxiv",
    "core",
    "openreview",
    "unpaywall",
    "open_access_button",
    "openlibrary",
    "internet_archive",
    "doab",
    "oapen",
    "gutenberg",
    "google_books",
    "worldbank",
    "bps",
    "data_go_id",
    "zenodo",
    "datacite",
    "dataverse",
    "osf",
    "oai",
    "wikipedia",
    "wikidata",
    "wayback",
    "orcid",
    "jdih",
    "katadata",
];
