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
    let mut v: Vec<Arc<dyn Provider>> = Vec::new();
    v.push(Arc::new(openalex::OpenAlex));
    v.push(Arc::new(crossref::Crossref));
    v.push(Arc::new(semantic_scholar::SemanticScholar));
    v.push(Arc::new(core_api::CoreApi));
    v.push(Arc::new(doaj::Doaj));
    v.push(Arc::new(europe_pmc::EuropePmc));
    v.push(Arc::new(arxiv::Arxiv));
    v.push(Arc::new(openreview::OpenReview));
    v.push(Arc::new(unpaywall::Unpaywall));
    v.push(Arc::new(open_access_button::OpenAccessButton));
    v.push(Arc::new(openlibrary::OpenLibrary));
    v.push(Arc::new(internet_archive::InternetArchive));
    v.push(Arc::new(doab::Doab));
    v.push(Arc::new(oapen::Oapen));
    v.push(Arc::new(gutenberg::Gutenberg));
    v.push(Arc::new(google_books::GoogleBooks));
    v.push(Arc::new(worldbank::WorldBank));
    v.push(Arc::new(bps::Bps));
    v.push(Arc::new(datagoid::DataGoId));
    v.push(Arc::new(zenodo::Zenodo));
    v.push(Arc::new(datacite::DataCite));
    v.push(Arc::new(dataverse::Dataverse));
    v.push(Arc::new(osf::Osf));
    v.push(Arc::new(oai::OaiHarvester::new()));
    v.push(Arc::new(wikimedia::Wikipedia));
    v.push(Arc::new(wikimedia::Wikidata));
    v.push(Arc::new(wayback::Wayback));
    v.push(Arc::new(orcid::Orcid));
    v.push(Arc::new(jdih::Jdih));
    v.push(Arc::new(katadata::Katadata));
    v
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

#[cfg(test)]
mod compile_probe {
    #[test]
    fn probe() {
        assert_eq!(2 + 2, 4);
    }
}
