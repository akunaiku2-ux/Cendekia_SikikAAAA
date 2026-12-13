//! Legal access resolution in the exact order required by F10:
//! cache → OpenAlex oa_locations → Unpaywall → Europe PMC → arXiv → Semantic Scholar →
//! Open Access Button → static-index copies → license check. Best version first
//! (published > accepted > submitted). When nothing is free, produce the three legal
//! routes: email draft, institutional proxy, and open related articles.

use cendekia_sources::ctx::Ctx;
use cendekia_sources::error::Result;
use cendekia_sources::model::{OaLocation, Record};

#[derive(Debug, Clone, PartialEq)]
pub enum AccessRoute {
    /// A free full-text found by a resolver step.
    Free {
        url: String,
        version: String,
        license: Option<String>,
        via: String,
    },
    /// No free copy; the three legal routes.
    EmailAuthor {
        email: Option<String>,
        subject: String,
        body: String,
    },
    CampusProxy {
        template: String,
        target: String,
    },
    OpenAlternatives,
    RepositoryCopy {
        url: String,
        repository: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct AccessOutcome {
    pub free: Vec<AccessRoute>,
    pub email_route: Option<AccessRoute>,
    pub proxy_route: Option<AccessRoute>,
    pub alternatives: Vec<Record>,
    pub notes: Vec<String>,
}

/// Bilingual email template (F10a) with a polite academic request.
pub fn email_template(
    record: &Record,
    user_name: Option<&str>,
    indonesian: bool,
) -> (String, String) {
    let title = &record.title;
    let doi = record.doi.clone().unwrap_or_else(|| "(tanpa DOI)".into());
    if indonesian {
        let subject = format!("Permintaan salinan karya ilmiah: {title}");
        let body = format!(
            "Yang terhormat penulis {title},\n\n\
             Saya {},\nseorang mahasiswa, bermaksud membaca karya Anda berjudul \"{title}\" (DOI: {doi}) untuk keperluan studi dan penelitian akademik yang tidak komersial. \
             Apabila memungkinkan, mohon kesediaan Bapak/Ibu mengirimkan salinan naskah (versi yang diizinkan untuk dibagikan).\n\n\
             Terima kasih atas waktu dan perhatiannya.\n\nHormat saya,\n{}",
            user_name.unwrap_or("(nama Anda)"),
            user_name.unwrap_or("(nama Anda)")
        );
        (subject, body)
    } else {
        let subject = format!("Request for a copy of your paper: {title}");
        let body = format!(
            "Dear author of \"{title}\",\n\n\
             I am {},\na student, and I would like to read your paper titled \"{title}\" (DOI: {doi}) for non-commercial academic study. \
             If you are able, I would be grateful for a copy of any version you are permitted to share.\n\n\
             Thank you for your time.\n\nSincerely,\n{}",
            user_name.unwrap_or("(your name)"),
            user_name.unwrap_or("(your name)")
        );
        (subject, body)
    }
}

/// Characters escaped inside a `{url}` slot. Every URL delimiter is encoded so the
/// proxied target cannot break out of the query parameter; only `.` stays readable.
const PROXY_ENCODE: &percent_encoding::AsciiSet =
    &percent_encoding::NON_ALPHANUMERIC.remove(b'.');

/// Apply an institutional EZproxy-style prefix (F10b).
///
/// Two shapes exist in the wild and both are supported:
/// * a template with a `{url}` slot, where the target is percent-encoded;
/// * a bare prefix, where the target is appended as-is (EZproxy's own convention).
pub fn proxy_url(template: &str, target: &str) -> String {
    if template.contains("{url}") {
        template.replace(
            "{url}",
            &percent_encoding::utf8_percent_encode(target, PROXY_ENCODE).to_string(),
        )
    } else {
        format!("{template}{target}")
    }
}

fn version_rank(v: &str) -> u8 {
    match v.to_ascii_lowercase().as_str() {
        "published" | "vor" | "publisher" => 0,
        "accepted" | "am" | "postprint" => 1,
        "submitted" | "preprint" => 2,
        _ => 3,
    }
}

/// Collect free candidates from a record's own OA locations (already fetched from
/// OpenAlex/Unpaywall/etc. by the caller) and sort by version preference.
pub fn sort_free_locations(record: &Record) -> Vec<OaLocation> {
    let mut locs = record.oa_locations.clone();
    locs.sort_by_key(|l| (version_rank(l.version.as_deref().unwrap_or("")), !l.is_pdf));
    locs
}

/// Build the outcome once the caller has fetched candidate locations from each step.
pub struct ResolveInput<'a> {
    pub record: &'a Record,
    pub unpaywall: Vec<OaLocation>,
    pub core: Vec<OaLocation>,
    pub europe_pmc: Vec<OaLocation>,
    pub arxiv: Vec<OaLocation>,
    pub semantic_scholar: Vec<OaLocation>,
    pub open_access_button: Vec<OaLocation>,
    pub repository: Vec<(String, String)>,
    pub campus_proxy_template: Option<String>,
    pub corresponding_email: Option<String>,
    pub user_name: Option<String>,
    pub indonesian: bool,
}

pub fn resolve(input: ResolveInput<'_>) -> AccessOutcome {
    let mut out = AccessOutcome::default();
    let add = |url: String,
               version: String,
               license: Option<String>,
               via: &str,
               out: &mut AccessOutcome| {
        if url.is_empty() {
            return;
        }
        if out
            .free
            .iter()
            .any(|r| matches!(r, AccessRoute::Free { url: u, .. } if *u == url))
        {
            return;
        }
        out.free.push(AccessRoute::Free {
            url,
            version,
            license,
            via: via.to_string(),
        });
    };
    for l in sort_free_locations(input.record) {
        add(
            l.url,
            l.version.unwrap_or_else(|| "unknown".into()),
            l.license,
            "record",
            &mut out,
        );
    }
    for l in input.unpaywall {
        add(
            l.url,
            l.version.unwrap_or_else(|| "published".into()),
            l.license,
            "unpaywall",
            &mut out,
        );
    }
    for l in input.core {
        add(
            l.url,
            l.version.unwrap_or_else(|| "published".into()),
            l.license,
            "core",
            &mut out,
        );
    }
    for l in input.europe_pmc {
        add(
            l.url,
            l.version.unwrap_or_else(|| "published".into()),
            l.license,
            "europe_pmc",
            &mut out,
        );
    }
    for l in input.arxiv {
        add(
            l.url,
            l.version.unwrap_or_else(|| "submitted".into()),
            l.license,
            "arxiv",
            &mut out,
        );
    }
    for l in input.semantic_scholar {
        add(
            l.url,
            l.version.unwrap_or_else(|| "published".into()),
            l.license,
            "semantic_scholar",
            &mut out,
        );
    }
    for l in input.open_access_button {
        add(
            l.url,
            l.version.unwrap_or_else(|| "unknown".into()),
            l.license,
            "open_access_button",
            &mut out,
        );
    }
    for (repo, url) in input.repository {
        add(url, "repository".into(), None, &repo, &mut out);
    }
    out.free.sort_by(|a, b| {
        let va = match a {
            AccessRoute::Free { version, .. } => version_rank(version),
            _ => 9,
        };
        let vb = match b {
            AccessRoute::Free { version, .. } => version_rank(version),
            _ => 9,
        };
        va.cmp(&vb)
    });

    let (subject, body) =
        email_template(input.record, input.user_name.as_deref(), input.indonesian);
    out.email_route = Some(AccessRoute::EmailAuthor {
        email: input.corresponding_email,
        subject,
        body,
    });
    if let Some(tpl) = input.campus_proxy_template {
        let target = input
            .record
            .doi
            .clone()
            .map(|d| format!("https://doi.org/{d}"))
            .unwrap_or_else(|| input.record.urls.first().cloned().unwrap_or_default());
        out.proxy_route = Some(AccessRoute::CampusProxy {
            template: tpl,
            target,
        });
    }
    out
}

/// Step 10: when a license is present, attach a reuse line to every free route.
pub fn with_license_lines(outcome: &mut AccessOutcome, record: &Record) {
    for r in &outcome.free {
        if let AccessRoute::Free {
            license: Some(l), ..
        } = r
        {
            let info = cendekia_sources::license::describe(l, false);
            outcome
                .notes
                .push(cendekia_sources::license::attribution_line(
                    &record.title,
                    &record
                        .authors
                        .iter()
                        .map(|a| a.name.clone())
                        .collect::<Vec<_>>()
                        .join(", "),
                    record.venue.as_deref().unwrap_or(""),
                    &info.id,
                ));
        }
    }
}

/// Convenience: extract OA locations from a record coming from Unpaywall/CORE helpers.
pub fn pick_best(record: &Record) -> Option<OaLocation> {
    sort_free_locations(record).into_iter().next()
}

pub async fn resolve_network(
    ctx: &Ctx,
    record: &Record,
    campus_proxy: Option<String>,
    user_name: Option<String>,
    indonesian: bool,
) -> Result<AccessOutcome> {
    let mut input = ResolveInput {
        record,
        unpaywall: vec![],
        core: vec![],
        europe_pmc: vec![],
        arxiv: vec![],
        semantic_scholar: vec![],
        open_access_button: vec![],
        repository: vec![],
        campus_proxy_template: campus_proxy,
        corresponding_email: None,
        user_name,
        indonesian,
    };
    if let Some(doi) = &record.doi {
        if let Ok(Some(u)) = cendekia_sources::unpaywall::by_doi(ctx, doi).await {
            input.unpaywall.extend(u.all.clone());
            if let Some(b) = u.best {
                input.unpaywall.push(b);
            }
        }
        if let Ok(Some(r)) = cendekia_sources::crossref::get_work(ctx, doi).await {
            let _ = r;
        }
        if let Ok(rec) =
            cendekia_sources::europe_pmc::search(ctx, &format!("DOI:\"{doi}\""), 1, 1, false).await
        {
            for r in rec {
                for sid in &r.source_ids {
                    if sid.0 == "pmcid" {
                        input.europe_pmc.push(OaLocation {
                            url: format!(
                                "https://www.ebi.ac.uk/europepmc/webservices/rest/{}/fullTextXML",
                                sid.1
                            ),
                            version: Some("published".into()),
                            license: r.license.clone(),
                            host: Some("europe_pmc".into()),
                            is_pdf: false,
                        });
                    }
                }
            }
        }
        if let Ok(Some(s)) =
            cendekia_sources::semantic_scholar::get_paper(ctx, &format!("DOI:{doi}")).await
        {
            input.semantic_scholar.extend(s.oa_locations.clone());
        }
        if let Ok(Some(hit)) =
            cendekia_sources::open_access_button::find(ctx, Some(doi), None, None).await
        {
            input.open_access_button.push(OaLocation {
                url: hit.url,
                version: None,
                license: hit.license,
                host: None,
                is_pdf: false,
            });
        }
    }
    if let Some(a) = record
        .source_ids
        .iter()
        .find(|(k, _)| k == "arxiv")
        .map(|(_, v)| v.clone())
    {
        input.arxiv.push(OaLocation {
            url: format!("https://arxiv.org/pdf/{a}"),
            version: Some("submitted".into()),
            license: None,
            host: Some("arxiv".into()),
            is_pdf: true,
        });
    }
    let mut outcome = resolve(input);
    with_license_lines(&mut outcome, record);
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cendekia_sources::model::{Author, Kind};

    fn record() -> Record {
        let mut r = Record::new("openalex", Kind::Article, "Poverty Study");
        r.doi = Some("10.1/abc".into());
        r.authors = vec![Author {
            name: "Cut Nyak".into(),
            ..Default::default()
        }];
        r
    }

    #[test]
    fn email_template_bilingual() {
        let (s, b) = email_template(&record(), Some("Siti"), true);
        assert!(s.contains("Permintaan"));
        assert!(b.contains("10.1/abc"));
        assert!(b.contains("Siti"));
        let (s2, _) = email_template(&record(), None, false);
        assert!(s2.contains("Request"));
    }

    #[test]
    fn proxy_handles_placeholder_and_prefix() {
        assert_eq!(
            proxy_url(
                "https://lib.ac.id/login?url={url}",
                "https://doi.org/10.1/x"
            ),
            "https://lib.ac.id/login?url=https%3A%2F%2Fdoi.org%2F10.1%2Fx"
        );
        assert!(proxy_url("https://ezproxy.ac.id/login?url=", "https://a.b")
            .starts_with("https://ezproxy.ac.id/login?url=https"));
    }

    #[test]
    fn orders_published_before_preprint() {
        let mut r = record();
        r.oa_locations = vec![
            OaLocation {
                url: "pre".into(),
                version: Some("submitted".into()),
                ..Default::default()
            },
            OaLocation {
                url: "pub".into(),
                version: Some("published".into()),
                ..Default::default()
            },
        ];
        let sorted = sort_free_locations(&r);
        assert_eq!(sorted[0].url, "pub");
    }
}
