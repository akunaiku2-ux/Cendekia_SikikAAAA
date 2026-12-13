//! Database ownership: one SQLite file (WAL) in the app's private storage.
//! Numbered migrations guarded by `PRAGMA user_version`; FTS5 tables for library,
//! notes and records. Every migration is idempotent within a transaction.

use rusqlite::Connection;

pub const MIGRATIONS: &[(&str, &str)] = &[
    (
        "001_core",
        r#"
        CREATE TABLE records (
            id_internal TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            title TEXT NOT NULL,
            title_alt TEXT,
            authors_json TEXT NOT NULL DEFAULT '[]',
            year INTEGER,
            date TEXT,
            venue TEXT,
            doi TEXT,
            isbn_json TEXT NOT NULL DEFAULT '[]',
            issn_json TEXT NOT NULL DEFAULT '[]',
            urls_json TEXT NOT NULL DEFAULT '[]',
            abstract TEXT,
            lang TEXT,
            subjects_json TEXT NOT NULL DEFAULT '[]',
            citation_count INTEGER,
            oa_status TEXT NOT NULL DEFAULT 'unknown',
            oa_locations_json TEXT NOT NULL DEFAULT '[]',
            license TEXT,
            funders_json TEXT NOT NULL DEFAULT '[]',
            is_retracted INTEGER,
            retraction_info TEXT,
            source_ids_json TEXT NOT NULL DEFAULT '[]',
            provenance_json TEXT NOT NULL DEFAULT '[]',
            fetched_at INTEGER NOT NULL,
            extra_json TEXT
        );
        CREATE INDEX idx_records_doi ON records(doi);
        CREATE INDEX idx_records_year ON records(year);
        CREATE TABLE record_sources (
            record_id TEXT NOT NULL,
            provider TEXT NOT NULL,
            external_id TEXT NOT NULL,
            PRIMARY KEY (record_id, provider, external_id)
        );
        CREATE VIRTUAL TABLE records_fts USING fts5(
            record_id UNINDEXED, title, abstract, authors
        );
        CREATE TABLE http_cache (
            cache_key TEXT PRIMARY KEY,
            url TEXT NOT NULL,
            stored_at INTEGER NOT NULL,
            ttl_secs INTEGER NOT NULL,
            body BLOB NOT NULL,
            etag TEXT
        );
        CREATE TABLE settings_kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);
        CREATE TABLE sources_status (
            provider TEXT PRIMARY KEY, state TEXT, last_ok INTEGER, last_error TEXT, count INTEGER DEFAULT 0
        );
        CREATE TABLE traffic_counters (
            host TEXT NOT NULL, day TEXT NOT NULL, requests INTEGER NOT NULL DEFAULT 0, bytes INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (host, day)
        );
        "#,
    ),
    (
        "002_library",
        r#"
        CREATE TABLE library_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            record_id TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'unread',
            favorite INTEGER NOT NULL DEFAULT 0,
            added_at INTEGER NOT NULL,
            last_opened INTEGER,
            last_page INTEGER,
            file_path TEXT,
            archive_url TEXT,
            UNIQUE(record_id)
        );
        CREATE TABLE collections (
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE, created_at INTEGER NOT NULL
        );
        CREATE TABLE item_collections (
            item_id INTEGER NOT NULL, collection_id INTEGER NOT NULL, PRIMARY KEY(item_id, collection_id)
        );
        CREATE TABLE tags (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE);
        CREATE TABLE item_tags (item_id INTEGER NOT NULL, tag_id INTEGER NOT NULL, PRIMARY KEY(item_id, tag_id));
        CREATE TABLE files (
            id INTEGER PRIMARY KEY AUTOINCREMENT, item_id INTEGER, path TEXT NOT NULL, mime TEXT,
            bytes INTEGER, sha256 TEXT, added_at INTEGER NOT NULL
        );
        CREATE TABLE highlights (
            id INTEGER PRIMARY KEY AUTOINCREMENT, item_id INTEGER NOT NULL, page INTEGER,
            rect_json TEXT, color TEXT, quote TEXT NOT NULL, note TEXT, created_at INTEGER NOT NULL,
            tag TEXT
        );
        CREATE TABLE notes (
            id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, body TEXT NOT NULL,
            daily_date TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
        );
        CREATE TABLE note_links (from_note INTEGER NOT NULL, to_note INTEGER NOT NULL, PRIMARY KEY(from_note, to_note));
        CREATE TABLE flashcards (
            id INTEGER PRIMARY KEY AUTOINCREMENT, deck TEXT NOT NULL DEFAULT 'Umum', front TEXT NOT NULL,
            back TEXT NOT NULL, item_id INTEGER, highlight_id INTEGER, due_at INTEGER NOT NULL,
            interval_days REAL NOT NULL DEFAULT 0, ease REAL NOT NULL DEFAULT 2.5, reps INTEGER NOT NULL DEFAULT 0,
            lapses INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL
        );
        CREATE TABLE card_reviews (
            id INTEGER PRIMARY KEY AUTOINCREMENT, card_id INTEGER NOT NULL, reviewed_at INTEGER NOT NULL,
            grade INTEGER NOT NULL, interval_days REAL NOT NULL
        );
        CREATE VIRTUAL TABLE library_fts USING fts5(item_id UNINDEXED, title, abstract, notes, highlights);
        CREATE VIRTUAL TABLE notes_fts USING fts5(note_id UNINDEXED, title, body);
        "#,
    ),
    (
        "003_projects",
        r#"
        CREATE TABLE matrix_projects (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, created_at INTEGER NOT NULL);
        CREATE TABLE matrix_columns (
            id INTEGER PRIMARY KEY AUTOINCREMENT, project_id INTEGER NOT NULL, name TEXT NOT NULL,
            position INTEGER NOT NULL, is_builtin INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE matrix_cells (
            id INTEGER PRIMARY KEY AUTOINCREMENT, project_id INTEGER NOT NULL, item_id INTEGER NOT NULL,
            column_id INTEGER NOT NULL, content TEXT NOT NULL DEFAULT '', ai_generated INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL, UNIQUE(project_id, item_id, column_id)
        );
        CREATE TABLE saved_searches (
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, query TEXT NOT NULL, filters_json TEXT NOT NULL DEFAULT '{}',
            alert_enabled INTEGER NOT NULL DEFAULT 0, alert_every_hours INTEGER NOT NULL DEFAULT 12,
            last_run INTEGER, created_at INTEGER NOT NULL
        );
        CREATE TABLE search_history (id INTEGER PRIMARY KEY AUTOINCREMENT, query TEXT NOT NULL, ran_at INTEGER NOT NULL, result_count INTEGER);
        CREATE TABLE seen_results (search_id INTEGER NOT NULL, record_id TEXT NOT NULL, first_seen INTEGER NOT NULL, PRIMARY KEY(search_id, record_id));
        CREATE TABLE alerts (id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, created_at INTEGER NOT NULL, read INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE opportunity_feeds (
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, url TEXT NOT NULL UNIQUE, kind TEXT NOT NULL DEFAULT 'cfp', enabled INTEGER NOT NULL DEFAULT 1
        );
        CREATE TABLE opportunities (
            id INTEGER PRIMARY KEY AUTOINCREMENT, feed_id INTEGER, title TEXT NOT NULL, link TEXT NOT NULL UNIQUE,
            summary TEXT, pub_date TEXT, deadline TEXT, status TEXT NOT NULL DEFAULT 'open', kind TEXT NOT NULL DEFAULT 'cfp',
            categories_json TEXT NOT NULL DEFAULT '[]'
        );
        CREATE TABLE download_queue (
            id INTEGER PRIMARY KEY AUTOINCREMENT, url TEXT NOT NULL UNIQUE, record_id TEXT, kind TEXT NOT NULL DEFAULT 'pdf',
            status TEXT NOT NULL DEFAULT 'queued', bytes_done INTEGER NOT NULL DEFAULT 0, bytes_total INTEGER,
            dest_path TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, error TEXT, priority INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE thesis_projects (
            id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, deadline TEXT, created_at INTEGER NOT NULL
        );
        CREATE TABLE thesis_chapters (
            id INTEGER PRIMARY KEY AUTOINCREMENT, project_id INTEGER NOT NULL, title TEXT NOT NULL,
            target_words INTEGER, current_words INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL DEFAULT 'todo', deadline TEXT,
            position INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE thesis_meetings (
            id INTEGER PRIMARY KEY AUTOINCREMENT, project_id INTEGER NOT NULL, date TEXT NOT NULL, advisor TEXT,
            notes TEXT, follow_up TEXT, done INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE thesis_links (chapter_id INTEGER NOT NULL, record_id TEXT NOT NULL, PRIMARY KEY(chapter_id, record_id));
        CREATE TABLE checklists (
            id INTEGER PRIMARY KEY AUTOINCREMENT, template_key TEXT, name TEXT NOT NULL, created_at INTEGER NOT NULL
        );
        CREATE TABLE checklist_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT, checklist_id INTEGER NOT NULL, title TEXT NOT NULL,
            done INTEGER NOT NULL DEFAULT 0, position INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE retraction_checks (record_id TEXT PRIMARY KEY, checked_at INTEGER NOT NULL, is_retracted INTEGER, info TEXT);
        CREATE TABLE link_checks (item_id INTEGER PRIMARY KEY, url TEXT NOT NULL, status INTEGER, ok INTEGER, checked_at INTEGER NOT NULL, archive_url TEXT);
        "#,
    ),
    (
        "004_reading",
        r#"
        ALTER TABLE library_items ADD COLUMN reading_progress REAL NOT NULL DEFAULT 0;
        CREATE TABLE zotero_state (k TEXT PRIMARY KEY, v TEXT NOT NULL);
        CREATE TABLE file_cache (k TEXT PRIMARY KEY, path TEXT NOT NULL, bytes INTEGER, added_at INTEGER NOT NULL);
        "#,
    ),
];

/// Apply all pending migrations. Returns the new user_version.
pub fn migrate(conn: &mut Connection) -> rusqlite::Result<i64> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let mut version = current;
    for (idx, (name, sql)) in MIGRATIONS.iter().enumerate() {
        let target = (idx + 1) as i64;
        if version >= target {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", target)?;
        tx.commit()?;
        let _ = name;
        version = target;
    }
    Ok(version)
}

/// Open (or create) the database with the right pragmas.
pub fn open(path: &std::path::Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn open_memory() -> rusqlite::Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    migrate(&mut conn)?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_to_latest_and_is_idempotent() {
        let mut conn = open_memory().unwrap();
        let v: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, MIGRATIONS.len() as i64);
        let v2 = migrate(&mut conn).unwrap();
        assert_eq!(v2, v);
    }

    #[test]
    fn fts5_available_and_queryable() {
        let conn = open_memory().unwrap();
        conn.execute("INSERT INTO library_fts(item_id, title, abstract, notes, highlights) VALUES(1,'Kemiskinan Aceh','analisis','catatan','kutipan')", []).unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM library_fts WHERE library_fts MATCH 'kemiskinan'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn all_core_tables_exist() {
        let conn = open_memory().unwrap();
        for t in [
            "records",
            "records_fts",
            "library_items",
            "collections",
            "highlights",
            "notes",
            "flashcards",
            "matrix_projects",
            "saved_searches",
            "opportunities",
            "download_queue",
            "thesis_projects",
            "checklists",
            "retraction_checks",
            "link_checks",
            "settings_kv",
            "sources_status",
            "traffic_counters",
            "zotero_state",
        ] {
            let n: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name = ?1",
                    [t],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "missing table {t}");
        }
    }
}

#[cfg(test)]
mod publish_probe {
    #[test]
    fn temporarily_failing_for_log_capture() {
        assert_eq!("probe", "force-failure");
    }
}
