//! F50 thesis progress + meetings, F52 daily/workflow helpers, saved searches and
//! alerts bookkeeping, download queue rows, retraction re-checks (F16), zotero state.

use rusqlite::{params, Connection};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Chapter {
    pub id: i64,
    pub title: String,
    pub target_words: Option<i64>,
    pub current_words: i64,
    pub status: String,
    pub deadline: Option<String>,
    pub position: i64,
}

pub fn create_project(
    conn: &Connection,
    title: &str,
    deadline: Option<&str>,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO thesis_projects(title, deadline, created_at) VALUES(?1, ?2, ?3)",
        params![
            title,
            deadline,
            cendekia_sources::model::cendekia_time_now()
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn add_chapter(
    conn: &Connection,
    project_id: i64,
    title: &str,
    target_words: Option<i64>,
    deadline: Option<&str>,
) -> rusqlite::Result<i64> {
    let pos: i64 = conn.query_row(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM thesis_chapters WHERE project_id = ?1",
        params![project_id],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO thesis_chapters(project_id, title, target_words, deadline, position) VALUES(?1,?2,?3,?4,?5)",
        params![project_id, title, target_words, deadline, pos],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn chapters(conn: &Connection, project_id: i64) -> Vec<Chapter> {
    conn.prepare("SELECT id, title, target_words, current_words, status, deadline, position FROM thesis_chapters WHERE project_id = ?1 ORDER BY position")
        .map(|mut s| {
            s.query_map(params![project_id], |r| {
                Ok(Chapter { id: r.get(0)?, title: r.get(1)?, target_words: r.get(2)?, current_words: r.get(3)?, status: r.get(4)?, deadline: r.get(5)?, position: r.get(6)? })
            })
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
        })
        .unwrap_or_default()
}

pub fn update_chapter(
    conn: &Connection,
    chapter_id: i64,
    current_words: i64,
    status: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE thesis_chapters SET current_words = ?1, status = ?2 WHERE id = ?3",
        params![current_words, status, chapter_id],
    )?;
    Ok(())
}

pub fn add_meeting(
    conn: &Connection,
    project_id: i64,
    date: &str,
    advisor: &str,
    notes: &str,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO thesis_meetings(project_id, date, advisor, notes) VALUES(?1,?2,?3,?4)",
        params![project_id, date, advisor, notes],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn meetings(
    conn: &Connection,
    project_id: i64,
) -> Vec<(i64, String, String, String, Option<String>, bool)> {
    conn.prepare("SELECT id, date, COALESCE(advisor,''), COALESCE(notes,''), follow_up, done FROM thesis_meetings WHERE project_id = ?1 ORDER BY date DESC")
        .map(|mut s| {
            s.query_map(params![project_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get::<_, i64>(5)? != 0)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

pub fn link_chapter_record(
    conn: &Connection,
    chapter_id: i64,
    record_id: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO thesis_links(chapter_id, record_id) VALUES(?1, ?2)",
        params![chapter_id, record_id],
    )?;
    Ok(())
}

/// F16: chapters linked to a retracted record.
pub fn chapters_using_record(conn: &Connection, record_id: &str) -> Vec<(i64, i64, String)> {
    conn.prepare("SELECT l.chapter_id, c.project_id, c.title FROM thesis_links l JOIN thesis_chapters c ON c.id = l.chapter_id WHERE l.record_id = ?1")
        .map(|mut s| s.query_map(params![record_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|rows| rows.flatten().collect()).unwrap_or_default())
        .unwrap_or_default()
}

// ── Saved searches / alerts ──────────────────────────────────────────────────

pub fn save_search(
    conn: &Connection,
    name: &str,
    query: &str,
    filters_json: &str,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO saved_searches(name, query, filters_json, alert_enabled, alert_every_hours, created_at) VALUES(?1,?2,?3,0,12,?4)",
        params![name, query, filters_json, cendekia_sources::model::cendekia_time_now()],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn saved_searches(conn: &Connection) -> Vec<(i64, String, String, bool, i64, Option<i64>)> {
    conn.prepare("SELECT id, name, query, alert_enabled, alert_every_hours, last_run FROM saved_searches ORDER BY id DESC")
        .map(|mut s| {
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, i64>(3)? != 0, r.get(4)?, r.get(5)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

pub fn set_alert(
    conn: &Connection,
    search_id: i64,
    enabled: bool,
    hours: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE saved_searches SET alert_enabled = ?1, alert_every_hours = ?2 WHERE id = ?3",
        params![enabled as i64, hours.max(1), search_id],
    )?;
    Ok(())
}

pub fn mark_seen(conn: &Connection, search_id: i64, record_id: &str) -> rusqlite::Result<bool> {
    let now = cendekia_sources::model::cendekia_time_now();
    let changed = conn.execute(
        "INSERT OR IGNORE INTO seen_results(search_id, record_id, first_seen) VALUES(?1, ?2, ?3)",
        params![search_id, record_id, now],
    )?;
    Ok(changed > 0)
}

pub fn add_alert(conn: &Connection, kind: &str, title: &str, body: &str) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO alerts(kind, title, body, created_at, read) VALUES(?1,?2,?3,?4,0)",
        params![
            kind,
            title,
            body,
            cendekia_sources::model::cendekia_time_now()
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn alerts(conn: &Connection, unread_only: bool) -> Vec<(i64, String, String, String, i64)> {
    let sql = if unread_only {
        "SELECT id, kind, title, body, created_at FROM alerts WHERE read = 0 ORDER BY created_at DESC LIMIT 100"
    } else {
        "SELECT id, kind, title, body, created_at FROM alerts ORDER BY created_at DESC LIMIT 100"
    };
    conn.prepare(sql)
        .map(|mut s| {
            s.query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
        })
        .unwrap_or_default()
}

pub fn mark_alert_read(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("UPDATE alerts SET read = 1 WHERE id = ?1", params![id])?;
    Ok(())
}

// ── Download queue (F45) ─────────────────────────────────────────────────────

pub fn queue_download(
    conn: &Connection,
    url: &str,
    record_id: Option<&str>,
    kind: &str,
) -> rusqlite::Result<i64> {
    let now = cendekia_sources::model::cendekia_time_now();
    conn.execute(
        "INSERT INTO download_queue(url, record_id, kind, status, created_at, updated_at) VALUES(?1,?2,?3,'queued',?4,?4)
         ON CONFLICT(url) DO NOTHING",
        params![url, record_id, kind, now],
    )?;
    conn.query_row(
        "SELECT id FROM download_queue WHERE url = ?1",
        params![url],
        |r| r.get(0),
    )
}

pub fn pending_downloads(conn: &Connection) -> Vec<(i64, String, Option<String>, String)> {
    conn.prepare("SELECT id, url, record_id, kind FROM download_queue WHERE status IN ('queued','paused','failed') ORDER BY priority DESC, id")
        .map(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map(|rows| rows.flatten().collect()).unwrap_or_default())
        .unwrap_or_default()
}

pub fn set_download_status(
    conn: &Connection,
    id: i64,
    status: &str,
    bytes_done: i64,
    bytes_total: Option<i64>,
    dest: Option<&str>,
    error: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE download_queue SET status = ?1, bytes_done = ?2, bytes_total = ?3, dest_path = COALESCE(?4, dest_path), error = ?5, updated_at = ?6 WHERE id = ?7",
        params![status, bytes_done, bytes_total, dest, error, cendekia_sources::model::cendekia_time_now(), id],
    )?;
    Ok(())
}

// ── Retraction checks (F13/F16) and traffic counters (F53) ──────────────────

pub fn record_retraction_check(
    conn: &Connection,
    record_id: &str,
    is_retracted: bool,
    info: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO retraction_checks(record_id, checked_at, is_retracted, info) VALUES(?1,?2,?3,?4)
         ON CONFLICT(record_id) DO UPDATE SET checked_at=excluded.checked_at, is_retracted=excluded.is_retracted, info=excluded.info",
        params![record_id, cendekia_sources::model::cendekia_time_now(), is_retracted as i64, info],
    )?;
    Ok(())
}

pub fn stale_retraction_checks(conn: &Connection, older_than_secs: i64) -> Vec<String> {
    let cutoff = cendekia_sources::model::cendekia_time_now() - older_than_secs;
    conn.prepare("SELECT record_id FROM retraction_checks WHERE checked_at < ?1")
        .map(|mut s| {
            s.query_map(params![cutoff], |r| r.get(0))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

pub fn bump_traffic(conn: &Connection, host: &str, bytes: i64) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO traffic_counters(host, day, requests, bytes) VALUES(?1, date('now'), 1, ?2)
         ON CONFLICT(host, day) DO UPDATE SET requests = requests + 1, bytes = bytes + excluded.bytes",
        params![host, bytes],
    )?;
    Ok(())
}

pub fn traffic(conn: &Connection) -> Vec<(String, String, i64, i64)> {
    conn.prepare("SELECT host, day, requests, bytes FROM traffic_counters ORDER BY day DESC, requests DESC LIMIT 500")
        .map(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map(|rows| rows.flatten().collect()).unwrap_or_default())
        .unwrap_or_default()
}

pub fn kv_set(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings_kv(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
        params![key, value],
    )?;
    Ok(())
}

pub fn kv_get(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row(
        "SELECT v FROM settings_kv WHERE k = ?1",
        params![key],
        |r| r.get(0),
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        cendekia_store::open_memory().unwrap()
    }

    #[test]
    fn thesis_chapters_and_meetings() {
        let c = conn();
        let pid = create_project(&c, "Skripsi", Some("2026-06-01")).unwrap();
        let ch = add_chapter(&c, pid, "Bab 1", Some(3000), None).unwrap();
        update_chapter(&c, ch, 1500, "writing").unwrap();
        assert_eq!(chapters(&c, pid)[0].current_words, 1500);
        add_meeting(&c, pid, "2026-01-10", "Dr. Cut", "revisi latar belakang").unwrap();
        assert_eq!(meetings(&c, pid).len(), 1);
        link_chapter_record(&c, ch, "doi-10.1_abc").unwrap();
        assert_eq!(chapters_using_record(&c, "doi-10.1_abc").len(), 1);
    }

    #[test]
    fn saved_search_and_seen_results() {
        let c = conn();
        let sid = save_search(&c, "Kemiskinan", "kemiskinan aceh", "{}").unwrap();
        set_alert(&c, sid, true, 6).unwrap();
        assert_eq!(saved_searches(&c)[0].3, true);
        assert!(mark_seen(&c, sid, "r1").unwrap());
        assert!(!mark_seen(&c, sid, "r1").unwrap());
    }

    #[test]
    fn download_queue_lifecycle() {
        let c = conn();
        let id = queue_download(&c, "https://x/a.pdf", Some("r1"), "pdf").unwrap();
        assert_eq!(pending_downloads(&c).len(), 1);
        set_download_status(&c, id, "done", 100, Some(100), Some("/tmp/a.pdf"), None).unwrap();
        assert!(pending_downloads(&c).is_empty());
    }

    #[test]
    fn traffic_and_kv() {
        let c = conn();
        bump_traffic(&c, "api.openalex.org", 5000).unwrap();
        bump_traffic(&c, "api.openalex.org", 1000).unwrap();
        let t = traffic(&c);
        assert_eq!(t[0].0, "api.openalex.org");
        assert_eq!(t[0].3, 6000);
        kv_set(&c, "theme", "dark").unwrap();
        assert_eq!(kv_get(&c, "theme").as_deref(), Some("dark"));
    }
}
