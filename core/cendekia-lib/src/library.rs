//! Library items, collections, tags, highlights, files, PDF annotations, link checks.

use cendekia_sources::model::Record;
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct LibraryItem {
    pub id: i64,
    pub record_id: String,
    pub title: String,
    pub authors: String,
    pub year: Option<i32>,
    pub venue: Option<String>,
    pub doi: Option<String>,
    pub status: String,
    pub favorite: bool,
    pub added_at: i64,
    pub last_page: Option<i64>,
    pub file_path: Option<String>,
    pub archive_url: Option<String>,
    pub collections: Vec<String>,
    pub tags: Vec<String>,
}

pub fn add(conn: &Connection, record: &Record) -> rusqlite::Result<i64> {
    crate::records::upsert(conn, record)?;
    conn.execute(
        "INSERT INTO library_items(record_id, status, favorite, added_at) VALUES(?1, 'unread', 0, ?2)
         ON CONFLICT(record_id) DO NOTHING",
        params![record.id_internal, cendekia_sources::model::cendekia_time_now()],
    )?;
    let id = conn.query_row(
        "SELECT id FROM library_items WHERE record_id = ?1",
        params![record.id_internal],
        |r| r.get(0),
    )?;
    conn.execute("DELETE FROM library_fts WHERE item_id = ?1", params![id])?;
    conn.execute(
        "INSERT INTO library_fts(item_id, title, abstract, notes, highlights) VALUES(?1, ?2, ?3, '', '')",
        params![id, record.title, record.abstract_.clone().unwrap_or_default()],
    )?;
    Ok(id)
}

pub fn remove(conn: &Connection, item_id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM library_items WHERE id = ?1", params![item_id])?;
    conn.execute(
        "DELETE FROM library_fts WHERE item_id = ?1",
        params![item_id],
    )?;
    conn.execute(
        "DELETE FROM highlights WHERE item_id = ?1",
        params![item_id],
    )?;
    conn.execute("DELETE FROM item_tags WHERE item_id = ?1", params![item_id])?;
    conn.execute(
        "DELETE FROM item_collections WHERE item_id = ?1",
        params![item_id],
    )?;
    Ok(())
}

pub fn list(
    conn: &Connection,
    collection: Option<&str>,
    tag: Option<&str>,
    status: Option<&str>,
    favorite_only: bool,
) -> Vec<LibraryItem> {
    let mut sql = String::from(
        "SELECT li.id, li.record_id, r.title, r.authors_json, r.year, r.venue, r.doi, li.status, li.favorite,
                li.added_at, li.last_page, li.file_path, li.archive_url
         FROM library_items li JOIN records r ON r.id_internal = li.record_id WHERE 1=1",
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(c) = collection {
        sql.push_str(&format!(" AND li.id IN (SELECT ic.item_id FROM item_collections ic JOIN collections co ON co.id = ic.collection_id WHERE co.name = ?{})", args.len() + 1));
        args.push(Box::new(c.to_string()));
    }
    if let Some(t) = tag {
        sql.push_str(&format!(" AND li.id IN (SELECT it.item_id FROM item_tags it JOIN tags tg ON tg.id = it.tag_id WHERE tg.name = ?{})", args.len() + 1));
        args.push(Box::new(t.to_string()));
    }
    if let Some(s) = status {
        sql.push_str(&format!(" AND li.status = ?{}", args.len() + 1));
        args.push(Box::new(s.to_string()));
    }
    if favorite_only {
        sql.push_str(" AND li.favorite = 1");
    }
    sql.push_str(" ORDER BY li.added_at DESC");
    let param_refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
    let Ok(mut stmt) = conn.prepare(&sql) else {
        return vec![];
    };
    let rows = stmt.query_map(param_refs.as_slice(), |r| {
        let authors: Vec<cendekia_sources::model::Author> =
            serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default();
        Ok(LibraryItem {
            id: r.get(0)?,
            record_id: r.get(1)?,
            title: r.get(2)?,
            authors: authors
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
                .join("; "),
            year: r.get(4)?,
            venue: r.get(5)?,
            doi: r.get(6)?,
            status: r.get(7)?,
            favorite: r.get::<_, i64>(8)? != 0,
            added_at: r.get(9)?,
            last_page: r.get(10)?,
            file_path: r.get(11)?,
            archive_url: r.get(12)?,
            collections: vec![],
            tags: vec![],
        })
    });
    let mut items: Vec<LibraryItem> = rows.map(|r| r.flatten().collect()).unwrap_or_default();
    for it in &mut items {
        it.collections = conn
            .prepare("SELECT co.name FROM collections co JOIN item_collections ic ON ic.collection_id = co.id WHERE ic.item_id = ?1")
            .ok()
            .and_then(|mut s| s.query_map(params![it.id], |r| r.get(0)).ok().map(|rows| rows.flatten().collect()))
            .unwrap_or_default();
        it.tags = conn
            .prepare("SELECT tg.name FROM tags tg JOIN item_tags it ON it.tag_id = tg.id WHERE it.item_id = ?1")
            .ok()
            .and_then(|mut s| s.query_map(params![it.id], |r| r.get(0)).ok().map(|rows| rows.flatten().collect()))
            .unwrap_or_default();
    }
    items
}

pub fn set_status(conn: &Connection, item_id: i64, status: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE library_items SET status = ?1 WHERE id = ?2",
        params![status, item_id],
    )?;
    Ok(())
}

pub fn toggle_favorite(conn: &Connection, item_id: i64) -> rusqlite::Result<bool> {
    conn.execute(
        "UPDATE library_items SET favorite = 1 - favorite WHERE id = ?1",
        params![item_id],
    )?;
    let f: i64 = conn.query_row(
        "SELECT favorite FROM library_items WHERE id = ?1",
        params![item_id],
        |r| r.get(0),
    )?;
    Ok(f != 0)
}

pub fn set_last_page(conn: &Connection, item_id: i64, page: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE library_items SET last_page = ?1, last_opened = ?2 WHERE id = ?3",
        params![page, cendekia_sources::model::cendekia_time_now(), item_id],
    )?;
    Ok(())
}

pub fn set_file(conn: &Connection, item_id: i64, path: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE library_items SET file_path = ?1 WHERE id = ?2",
        params![path, item_id],
    )?;
    conn.execute(
        "INSERT INTO files(item_id, path, added_at) VALUES(?1, ?2, ?3)",
        params![item_id, path, cendekia_sources::model::cendekia_time_now()],
    )?;
    Ok(())
}

pub fn create_collection(conn: &Connection, name: &str) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO collections(name, created_at) VALUES(?1, ?2) ON CONFLICT(name) DO NOTHING",
        params![name, cendekia_sources::model::cendekia_time_now()],
    )?;
    conn.query_row(
        "SELECT id FROM collections WHERE name = ?1",
        params![name],
        |r| r.get(0),
    )
}

pub fn collections(conn: &Connection) -> Vec<(i64, String)> {
    conn.prepare("SELECT id, name FROM collections ORDER BY name")
        .map(|mut s| {
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

pub fn assign_collection(
    conn: &Connection,
    item_id: i64,
    collection_id: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO item_collections(item_id, collection_id) VALUES(?1, ?2)",
        params![item_id, collection_id],
    )?;
    Ok(())
}

pub fn add_tag(conn: &Connection, item_id: i64, tag: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO tags(name) VALUES(?1) ON CONFLICT(name) DO NOTHING",
        params![tag],
    )?;
    let tag_id: i64 = conn.query_row("SELECT id FROM tags WHERE name = ?1", params![tag], |r| {
        r.get(0)
    })?;
    conn.execute(
        "INSERT OR IGNORE INTO item_tags(item_id, tag_id) VALUES(?1, ?2)",
        params![item_id, tag_id],
    )?;
    Ok(())
}

pub fn tags(conn: &Connection) -> Vec<(i64, String)> {
    conn.prepare("SELECT id, name FROM tags ORDER BY name")
        .map(|mut s| {
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

/// Highlight with color + note; annotations live in the DB, never in the PDF file.
#[allow(clippy::too_many_arguments)]
pub fn add_highlight(
    conn: &Connection,
    item_id: i64,
    page: i64,
    quote: &str,
    color: &str,
    note: Option<&str>,
    rect_json: Option<&str>,
    tag: Option<&str>,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO highlights(item_id, page, rect_json, color, quote, note, created_at, tag) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![item_id, page, rect_json, color, quote, note, cendekia_sources::model::cendekia_time_now(), tag],
    )?;
    let id = conn.last_insert_rowid();
    refresh_library_fts(conn, item_id)?;
    Ok(id)
}

/// One stored highlight: (id, page, quote, color, note, tag).
pub type HighlightRow = (i64, i64, String, String, Option<String>, Option<String>);

pub fn highlights(conn: &Connection, item_id: i64) -> Vec<HighlightRow> {
    conn.prepare(
        "SELECT id, page, quote, color, note, tag FROM highlights WHERE item_id = ?1 ORDER BY page",
    )
    .map(|mut s| {
        s.query_map(params![item_id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    })
    .unwrap_or_default()
}

pub fn update_highlight_note(
    conn: &Connection,
    highlight_id: i64,
    note: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE highlights SET note = ?1 WHERE id = ?2",
        params![note, highlight_id],
    )?;
    let item: Option<i64> = conn
        .query_row(
            "SELECT item_id FROM highlights WHERE id = ?1",
            params![highlight_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(item_id) = item {
        refresh_library_fts(conn, item_id)?;
    }
    Ok(())
}

pub fn refresh_library_fts(conn: &Connection, item_id: i64) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM library_fts WHERE item_id = ?1",
        params![item_id],
    )?;
    let title: String = conn.query_row(
        "SELECT r.title FROM library_items li JOIN records r ON r.id_internal = li.record_id WHERE li.id = ?1",
        params![item_id],
        |r| r.get(0),
    )?;
    let abstract_: String = conn
        .query_row("SELECT COALESCE(r.abstract,'') FROM library_items li JOIN records r ON r.id_internal = li.record_id WHERE li.id = ?1", params![item_id], |r| r.get(0))
        .unwrap_or_default();
    let highlights_text: String = conn
        .query_row("SELECT COALESCE(group_concat(quote || ' ' || COALESCE(note,'')), '') FROM highlights WHERE item_id = ?1", params![item_id], |r| r.get(0))
        .unwrap_or_default();
    conn.execute(
        "INSERT INTO library_fts(item_id, title, abstract, notes, highlights) VALUES(?1, ?2, ?3, '', ?4)",
        params![item_id, title, abstract_, highlights_text],
    )?;
    Ok(())
}

/// Offline full-text search across metadata, notes and highlights.
pub fn search(conn: &Connection, query: &str, limit: usize) -> Vec<i64> {
    let fts_q = query
        .split_whitespace()
        .map(|t| format!("\"{}\"", t.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" AND ");
    if fts_q.is_empty() {
        return vec![];
    }
    conn.prepare("SELECT item_id FROM library_fts WHERE library_fts MATCH ?1 LIMIT ?2")
        .map(|mut s| {
            s.query_map(params![fts_q, limit as i64], |r| r.get(0))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

/// Record a link check and cache an archive URL (F11).
pub fn record_link_check(
    conn: &Connection,
    item_id: i64,
    url: &str,
    status: u16,
    ok: bool,
    archive: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO link_checks(item_id, url, status, ok, checked_at, archive_url) VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(item_id) DO UPDATE SET url=excluded.url, status=excluded.status, ok=excluded.ok, checked_at=excluded.checked_at, archive_url=excluded.archive_url",
        params![item_id, url, status as i64, ok as i64, cendekia_sources::model::cendekia_time_now(), archive],
    )?;
    if let Some(a) = archive {
        conn.execute(
            "UPDATE library_items SET archive_url = ?1 WHERE id = ?2",
            params![a, item_id],
        )?;
    }
    Ok(())
}

pub fn dead_links(conn: &Connection) -> Vec<(i64, String, Option<String>)> {
    conn.prepare("SELECT item_id, url, archive_url FROM link_checks WHERE ok = 0")
        .map(|mut s| {
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cendekia_sources::model::Kind;

    fn setup() -> (Connection, i64) {
        let c = cendekia_store::open_memory().unwrap();
        let mut r = Record::new("x", Kind::Article, "Poverty in Aceh");
        r.abstract_ = Some("analysis".into());
        r.compute_id();
        let id = add(&c, &r).unwrap();
        (c, id)
    }

    #[test]
    fn add_list_status_and_favorite() {
        let (c, id) = setup();
        assert_eq!(list(&c, None, None, None, false).len(), 1);
        set_status(&c, id, "read").unwrap();
        assert!(toggle_favorite(&c, id).unwrap());
        assert_eq!(list(&c, None, None, Some("read"), true).len(), 1);
    }

    #[test]
    fn collections_and_tags_filter() {
        let (c, id) = setup();
        let cid = create_collection(&c, "Skripsi").unwrap();
        assign_collection(&c, id, cid).unwrap();
        add_tag(&c, id, "kemiskinan").unwrap();
        assert_eq!(list(&c, Some("Skripsi"), None, None, false).len(), 1);
        assert_eq!(list(&c, None, Some("kemiskinan"), None, false).len(), 1);
    }

    #[test]
    fn highlight_updates_fts() {
        let (c, id) = setup();
        add_highlight(
            &c,
            id,
            3,
            "kemiskinan pesisir meningkat",
            "yellow",
            Some("catatan"),
            None,
            Some("teori"),
        )
        .unwrap();
        assert_eq!(search(&c, "pesisir", 10), vec![id]);
        let hs = highlights(&c, id);
        assert_eq!(hs.len(), 1);
        assert_eq!(hs[0].3, "yellow");
    }

    #[test]
    fn remove_cleans_related_rows() {
        let (c, id) = setup();
        add_highlight(&c, id, 1, "q", "green", None, None, None).unwrap();
        remove(&c, id).unwrap();
        assert!(list(&c, None, None, None, false).is_empty());
        assert!(search(&c, "poverty", 10).is_empty());
    }
}
