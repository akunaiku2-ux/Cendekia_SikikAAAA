//! Zettelkasten notes (F52): Markdown with [[wiki links]], backlinks, @citation keys,
//! daily notes, FTS5 search and graph data for the Canvas view.

use rusqlite::{params, Connection};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub daily_date: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NoteGraph {
    pub nodes: Vec<(i64, String)>,
    pub edges: Vec<(i64, i64)>,
}

/// Extract wiki-style links `[[Target]]` and their display text.
pub fn wiki_links(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("[[") {
        rest = &rest[start + 2..];
        if let Some(end) = rest.find("]]") {
            let target = rest[..end]
                .split('|')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !target.is_empty() {
                out.push(target);
            }
            rest = &rest[end + 2..];
        } else {
            break;
        }
    }
    out
}

/// Extract `@key` citation markers (matched against DOIs/last names by callers).
pub fn citation_keys(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    for token in body.split_whitespace() {
        if let Some(rest) = token.strip_prefix('@') {
            let cleaned: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '/' || *c == '.')
                .collect();
            if cleaned.len() >= 2 {
                out.push(cleaned);
            }
        }
    }
    out
}

pub fn create(
    conn: &Connection,
    title: &str,
    body: &str,
    daily_date: Option<&str>,
) -> rusqlite::Result<i64> {
    let now = cendekia_sources::model::cendekia_time_now();
    conn.execute(
        "INSERT INTO notes(title, body, daily_date, created_at, updated_at) VALUES(?1, ?2, ?3, ?4, ?4)",
        params![title, body, daily_date, now],
    )?;
    let id = conn.last_insert_rowid();
    reindex(conn, id)?;
    resolve_links(conn, id, body)?;
    Ok(id)
}

pub fn update(conn: &Connection, id: i64, title: &str, body: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE notes SET title = ?1, body = ?2, updated_at = ?3 WHERE id = ?4",
        params![
            title,
            body,
            cendekia_sources::model::cendekia_time_now(),
            id
        ],
    )?;
    reindex(conn, id)?;
    conn.execute("DELETE FROM note_links WHERE from_note = ?1", params![id])?;
    resolve_links(conn, id, body)?;
    Ok(())
}

fn reindex(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM notes_fts WHERE note_id = ?1", params![id])?;
    let (title, body): (String, String) = conn.query_row(
        "SELECT title, body FROM notes WHERE id = ?1",
        params![id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    conn.execute(
        "INSERT INTO notes_fts(note_id, title, body) VALUES(?1, ?2, ?3)",
        params![id, title, body],
    )?;
    Ok(())
}

/// Resolve [[wiki]] targets to note ids, creating stub notes when missing.
fn resolve_links(conn: &Connection, from: i64, body: &str) -> rusqlite::Result<()> {
    for target in wiki_links(body) {
        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM notes WHERE title = ?1",
                params![target],
                |r| r.get(0),
            )
            .ok();
        let target_id = match existing {
            Some(id) => id,
            None => {
                let now = cendekia_sources::model::cendekia_time_now();
                conn.execute(
                    "INSERT INTO notes(title, body, created_at, updated_at) VALUES(?1, '', ?2, ?2)",
                    params![target, now],
                )?;
                let id = conn.last_insert_rowid();
                reindex(conn, id)?;
                id
            }
        };
        if target_id != from {
            conn.execute(
                "INSERT OR IGNORE INTO note_links(from_note, to_note) VALUES(?1, ?2)",
                params![from, target_id],
            )?;
        }
    }
    Ok(())
}

pub fn get(conn: &Connection, id: i64) -> Option<Note> {
    conn.query_row(
        "SELECT id, title, body, daily_date, created_at, updated_at FROM notes WHERE id = ?1",
        params![id],
        |r| {
            Ok(Note {
                id: r.get(0)?,
                title: r.get(1)?,
                body: r.get(2)?,
                daily_date: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        },
    )
    .ok()
}

pub fn backlinks(conn: &Connection, id: i64) -> Vec<(i64, String)> {
    conn.prepare("SELECT n.id, n.title FROM note_links l JOIN notes n ON n.id = l.from_note WHERE l.to_note = ?1")
        .map(|mut s| s.query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?))).map(|rows| rows.flatten().collect()).unwrap_or_default())
        .unwrap_or_default()
}

pub fn search(conn: &Connection, query: &str, limit: usize) -> Vec<(i64, String)> {
    let fts_q = query
        .split_whitespace()
        .map(|t| format!("\"{}\"", t.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" AND ");
    if fts_q.is_empty() {
        return vec![];
    }
    conn.prepare("SELECT n.id, n.title FROM notes_fts f JOIN notes n ON n.id = f.note_id WHERE notes_fts MATCH ?1 LIMIT ?2")
        .map(|mut s| s.query_map(params![fts_q, limit as i64], |r| Ok((r.get(0)?, r.get(1)?))).map(|rows| rows.flatten().collect()).unwrap_or_default())
        .unwrap_or_default()
}

pub fn list(conn: &Connection) -> Vec<(i64, String)> {
    conn.prepare("SELECT id, title FROM notes ORDER BY updated_at DESC")
        .map(|mut s| {
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

pub fn graph(conn: &Connection) -> NoteGraph {
    let nodes = list(conn);
    let edges = conn
        .prepare("SELECT from_note, to_note FROM note_links")
        .map(|mut s| {
            s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    NoteGraph { nodes, edges }
}

pub fn daily(conn: &Connection, date: &str) -> rusqlite::Result<i64> {
    if let Ok(id) = conn.query_row(
        "SELECT id FROM notes WHERE daily_date = ?1",
        params![date],
        |r| r.get(0),
    ) {
        return Ok(id);
    }
    create(conn, &format!("Catatan {date}"), "", Some(date))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        cendekia_store::open_memory().unwrap()
    }

    #[test]
    fn extracts_wiki_links_and_keys() {
        assert_eq!(
            wiki_links("Lihat [[Teori Kemiskinan]] dan [[Metode|metode]]"),
            vec!["Teori Kemiskinan", "Metode"]
        );
        assert_eq!(
            citation_keys("klaim @10.1/abc dan @Santoso2020"),
            vec!["10.1/abc", "Santoso2020"]
        );
    }

    #[test]
    fn creates_links_and_backlinks_with_stubs() {
        let c = conn();
        let a = create(&c, "Indeks", "Tautan ke [[Teori Kemiskinan]]", None).unwrap();
        let stubs = list(&c);
        assert_eq!(stubs.len(), 2);
        let target = stubs.iter().find(|(id, _)| *id != a).unwrap().0;
        let back = backlinks(&c, target);
        assert_eq!(back[0].0, a);
    }

    #[test]
    fn search_and_update() {
        let c = conn();
        let id = create(&c, "Kemiskinan", "Analisis pesisir Aceh", None).unwrap();
        assert_eq!(search(&c, "pesisir", 3)[0].0, id);
        update(&c, id, "Kemiskinan", "Analisis pesisir dan pedesaan").unwrap();
        assert_eq!(search(&c, "pedesaan", 3)[0].0, id);
    }

    #[test]
    fn daily_note_is_unique_per_date() {
        let c = conn();
        let a = daily(&c, "2026-12-13").unwrap();
        let b = daily(&c, "2026-12-13").unwrap();
        assert_eq!(a, b);
    }
}
