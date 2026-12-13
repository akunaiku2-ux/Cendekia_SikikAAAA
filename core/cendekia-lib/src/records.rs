//! Persist and search fetched records (records table + FTS5).

use cendekia_sources::model::{Author, Kind, OaLocation, OaStatus, Provenance, Record};
use rusqlite::{params, Connection};

pub fn upsert(conn: &Connection, r: &Record) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO records(id_internal, kind, title, title_alt, authors_json, year, date, venue, doi,
          isbn_json, issn_json, urls_json, abstract, lang, subjects_json, citation_count, oa_status,
          oa_locations_json, license, funders_json, is_retracted, retraction_info, source_ids_json,
          provenance_json, fetched_at, extra_json)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26)
         ON CONFLICT(id_internal) DO UPDATE SET
           title=excluded.title, authors_json=excluded.authors_json, year=excluded.year, venue=excluded.venue,
           doi=excluded.doi, urls_json=excluded.urls_json, abstract=excluded.abstract, citation_count=excluded.citation_count,
           oa_status=excluded.oa_status, oa_locations_json=excluded.oa_locations_json, license=excluded.license,
           is_retracted=excluded.is_retracted, retraction_info=excluded.retraction_info,
           source_ids_json=excluded.source_ids_json, provenance_json=excluded.provenance_json, fetched_at=excluded.fetched_at",
        params![
            r.id_internal,
            kind_str(r.kind),
            r.title,
            r.title_alt,
            serde_json::to_string(&r.authors).unwrap_or_default(),
            r.year,
            r.date,
            r.venue,
            r.doi,
            serde_json::to_string(&r.isbn).unwrap_or_default(),
            serde_json::to_string(&r.issn).unwrap_or_default(),
            serde_json::to_string(&r.urls).unwrap_or_default(),
            r.abstract_,
            r.lang,
            serde_json::to_string(&r.subjects).unwrap_or_default(),
            r.citation_count,
            r.oa_status.as_str(),
            serde_json::to_string(&r.oa_locations).unwrap_or_default(),
            r.license,
            serde_json::to_string(&r.funders).unwrap_or_default(),
            r.is_retracted.map(|b| b as i64),
            r.retraction_info,
            serde_json::to_string(&r.source_ids).unwrap_or_default(),
            serde_json::to_string(&r.provenance).unwrap_or_default(),
            r.fetched_at,
            r.extra_json,
        ],
    )?;
    conn.execute(
        "DELETE FROM records_fts WHERE record_id = ?1",
        params![r.id_internal],
    )?;
    conn.execute(
        "INSERT INTO records_fts(record_id, title, abstract, authors) VALUES(?1, ?2, ?3, ?4)",
        params![
            r.id_internal,
            r.title,
            r.abstract_.clone().unwrap_or_default(),
            r.authors
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
                .join("; ")
        ],
    )?;
    Ok(())
}

pub fn kind_str(k: Kind) -> &'static str {
    k.as_str()
}

pub fn kind_from(s: &str) -> Kind {
    match s {
        "article" => Kind::Article,
        "book" => Kind::Book,
        "dataset" => Kind::Dataset,
        "thesis" => Kind::Thesis,
        "gov" => Kind::Gov,
        "journal" => Kind::Journal,
        "preprint" => Kind::Preprint,
        "conference_paper" => Kind::ConferencePaper,
        "software" => Kind::Software,
        _ => Kind::Other,
    }
}

pub fn get(conn: &Connection, id: &str) -> Option<Record> {
    conn.query_row(
        "SELECT id_internal,kind,title,title_alt,authors_json,year,date,venue,doi,isbn_json,issn_json,urls_json,
                abstract,lang,subjects_json,citation_count,oa_status,oa_locations_json,license,funders_json,
                is_retracted,retraction_info,source_ids_json,provenance_json,fetched_at,extra_json
         FROM records WHERE id_internal = ?1",
        params![id],
        row_to_record,
    )
    .ok()
}

fn row_to_record(r: &rusqlite::Row<'_>) -> rusqlite::Result<Record> {
    Ok(Record {
        id_internal: r.get(0)?,
        kind: kind_from(&r.get::<_, String>(1)?),
        title: r.get(2)?,
        title_alt: r.get(3)?,
        authors: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
        year: r.get(5)?,
        date: r.get(6)?,
        venue: r.get(7)?,
        doi: r.get(8)?,
        isbn: serde_json::from_str(&r.get::<_, String>(9)?).unwrap_or_default(),
        issn: serde_json::from_str(&r.get::<_, String>(10)?).unwrap_or_default(),
        urls: serde_json::from_str(&r.get::<_, String>(11)?).unwrap_or_default(),
        abstract_: r.get(12)?,
        lang: r.get(13)?,
        subjects: serde_json::from_str(&r.get::<_, String>(14)?).unwrap_or_default(),
        citation_count: r.get(15)?,
        oa_status: OaStatus::parse(&r.get::<_, String>(16)?),
        oa_locations: serde_json::from_str::<Vec<OaLocation>>(&r.get::<_, String>(17)?)
            .unwrap_or_default(),
        license: r.get(18)?,
        funders: serde_json::from_str(&r.get::<_, String>(19)?).unwrap_or_default(),
        is_retracted: r.get::<_, Option<i64>>(20)?.map(|v| v != 0),
        retraction_info: r.get(21)?,
        source_ids: serde_json::from_str(&r.get::<_, String>(22)?).unwrap_or_default(),
        provenance: serde_json::from_str::<Vec<Provenance>>(&r.get::<_, String>(23)?)
            .unwrap_or_default(),
        fetched_at: r.get(24)?,
        extra_json: r.get(25)?,
    })
}

/// Records created offline (by hand) need authors too.
pub fn manual(
    conn: &Connection,
    title: &str,
    authors: &[&str],
    year: Option<i32>,
    venue: Option<&str>,
    doi: Option<&str>,
) -> rusqlite::Result<Record> {
    let mut r = Record::new("manual", Kind::Other, title);
    r.provenance[0].external_id = format!("manual-{}", cendekia_sources::model::short_hash(title));
    r.authors = authors
        .iter()
        .map(|a| Author {
            name: (*a).to_string(),
            ..Default::default()
        })
        .collect();
    r.year = year;
    r.venue = venue.map(|s| s.to_string());
    r.doi = doi.and_then(cendekia_sources::normalize::norm_doi);
    r.compute_id();
    upsert(conn, &r)?;
    Ok(r)
}

pub fn full_text_search(conn: &Connection, query: &str, limit: usize) -> Vec<Record> {
    let fts_q = query
        .split_whitespace()
        .map(|t| format!("\"{}\"", t.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" AND ");
    if fts_q.is_empty() {
        return vec![];
    }
    let mut stmt = match conn.prepare(
        "SELECT r.id_internal,r.kind,r.title,r.title_alt,r.authors_json,r.year,r.date,r.venue,r.doi,r.isbn_json,
                r.issn_json,r.urls_json,r.abstract,r.lang,r.subjects_json,r.citation_count,r.oa_status,
                r.oa_locations_json,r.license,r.funders_json,r.is_retracted,r.retraction_info,r.source_ids_json,
                r.provenance_json,r.fetched_at,r.extra_json
         FROM records_fts f JOIN records r ON r.id_internal = f.record_id
         WHERE records_fts MATCH ?1 LIMIT ?2",
    ) {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    let rows = stmt.query_map(params![fts_q, limit as i64], row_to_record);
    rows.map(|r| r.flatten().collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        cendekia_store::open_memory().unwrap()
    }

    #[test]
    fn roundtrips_record() {
        let c = conn();
        let mut r = Record::new("openalex", Kind::Article, "Analisis Kemiskinan");
        r.authors = vec![Author {
            name: "Budi".into(),
            ..Default::default()
        }];
        r.year = Some(2020);
        r.doi = Some("10.1/abc".into());
        r.compute_id();
        upsert(&c, &r).unwrap();
        let back = get(&c, &r.id_internal).unwrap();
        assert_eq!(back.title, "Analisis Kemiskinan");
        assert_eq!(back.authors[0].name, "Budi");
        let hits = full_text_search(&c, "kemiskinan", 10);
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn manual_entry_and_search() {
        let c = conn();
        let r = manual(
            &c,
            "Catatan Kuliah Metodologi",
            &["Saya"],
            Some(2024),
            None,
            None,
        )
        .unwrap();
        assert!(!r.id_internal.is_empty());
        assert_eq!(full_text_search(&c, "metodologi", 5).len(), 1);
    }
}
