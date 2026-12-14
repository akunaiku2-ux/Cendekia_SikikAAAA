//! F53 full export (ZIP: JSON + files), F54 `.cendekia` share bundle (zstd JSON),
//! QR payload chunking with checksums, and full data wipe.

use std::io::{Cursor, Write};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportBundle {
    pub schema_version: u32,
    pub exported_at: i64,
    pub app_version: String,
    pub records: Vec<serde_json::Value>,
    pub library_items: Vec<serde_json::Value>,
    pub collections: Vec<serde_json::Value>,
    pub highlights: Vec<serde_json::Value>,
    pub notes: Vec<serde_json::Value>,
    pub flashcards: Vec<serde_json::Value>,
    pub matrix_projects: Vec<serde_json::Value>,
    pub saved_searches: Vec<serde_json::Value>,
    pub thesis_projects: Vec<serde_json::Value>,
    pub checklists: Vec<serde_json::Value>,
    pub settings: Vec<serde_json::Value>,
    /// Files are carried separately as raw bytes in the ZIP: name → content.
    #[serde(skip)]
    pub files: Vec<(String, Vec<u8>)>,
}

pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn dump_table(conn: &Connection, table: &str) -> Vec<serde_json::Value> {
    let Ok(mut stmt) = conn.prepare(&format!("SELECT * FROM {table}")) else {
        return vec![];
    };
    let cols: Vec<String> = stmt.column_names().iter().map(|c| c.to_string()).collect();
    let n = cols.len();
    let mapping = stmt.query_map([], |r| {
        let mut obj = serde_json::Map::new();
        for (i, _) in cols.iter().enumerate().take(n) {
            let v: rusqlite::types::Value = r.get(i)?;
            let json = match v {
                rusqlite::types::Value::Null => serde_json::Value::Null,
                rusqlite::types::Value::Integer(i) => serde_json::Value::from(i),
                rusqlite::types::Value::Real(f) => serde_json::Value::from(f),
                rusqlite::types::Value::Text(t) => serde_json::Value::from(t),
                rusqlite::types::Value::Blob(b) => {
                    serde_json::Value::from(format!("base64:{}", sha_hex(&b)))
                }
            };
            obj.insert(cols[i].clone(), json);
        }
        Ok(serde_json::Value::Object(obj))
    });
    mapping
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
}

fn sha_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn build_export(conn: &Connection) -> ExportBundle {
    ExportBundle {
        schema_version: SCHEMA_VERSION,
        exported_at: cendekia_sources::model::cendekia_time_now(),
        // Same constant the HTTP User-Agent and JNI `version` op report, so an exported
        // bundle can never claim a version the app is not running.
        app_version: cendekia_sources::http::VERSION.into(),
        records: dump_table(conn, "records"),
        library_items: dump_table(conn, "library_items"),
        collections: dump_table(conn, "collections"),
        highlights: dump_table(conn, "highlights"),
        notes: dump_table(conn, "notes"),
        flashcards: dump_table(conn, "flashcards"),
        matrix_projects: dump_table(conn, "matrix_projects"),
        saved_searches: dump_table(conn, "saved_searches"),
        thesis_projects: dump_table(conn, "thesis_projects"),
        checklists: dump_table(conn, "checklists"),
        settings: dump_table(conn, "settings_kv"),
        files: vec![],
    }
}

/// Full export ZIP: `data.json` + `files/` entries.
pub fn export_zip(conn: &Connection, files: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    let mut bundle = build_export(conn);
    bundle.files = files;
    let mut out = Vec::new();
    {
        let cursor = Cursor::new(&mut out);
        let mut zip = zip::ZipWriter::new(cursor);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        if zip.start_file("data.json", opts).is_ok() {
            let json = serde_json::to_vec_pretty(&bundle).unwrap_or_default();
            let _ = zip.write_all(&json);
        }
        for (name, bytes) in &bundle.files {
            let safe = name.replace("..", "_").replace('/', "_");
            if zip.start_file(format!("files/{safe}"), opts).is_ok() {
                let _ = zip.write_all(bytes);
            }
        }
        let _ = zip.finish();
    }
    out
}

/// F54 `.cendekia` bundle (zstd-compressed JSON).
pub fn share_bundle(value: &serde_json::Value) -> Vec<u8> {
    let json = serde_json::to_vec(value).unwrap_or_default();
    zstd::stream::encode_all(Cursor::new(json), 10).unwrap_or_default()
}

pub fn read_share_bundle(bytes: &[u8]) -> Result<serde_json::Value, String> {
    let json = zstd::stream::decode_all(Cursor::new(bytes))
        .map_err(|e| format!("bundel tidak valid: {e}"))?;
    serde_json::from_slice(&json).map_err(|e| format!("bundel JSON tidak valid: {e}"))
}

/// Import a share bundle into the DB with a preview count (no duplicates).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportPreview {
    pub records: usize,
    pub notes: usize,
    pub flashcards: usize,
    pub duplicates_skipped: usize,
}

pub fn preview_import(conn: &Connection, value: &serde_json::Value) -> ImportPreview {
    let mut p = ImportPreview::default();
    if let Some(records) = value.get("records").and_then(|r| r.as_array()) {
        for r in records {
            p.records += 1;
            if let Some(id) = r.get("id_internal").and_then(|i| i.as_str()) {
                if crate::records::get(conn, id).is_some() {
                    p.duplicates_skipped += 1;
                }
            }
        }
    }
    p.notes = value
        .get("notes")
        .and_then(|n| n.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    p.flashcards = value
        .get("flashcards")
        .and_then(|n| n.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    p
}

pub fn import_records(conn: &Connection, value: &serde_json::Value) -> rusqlite::Result<usize> {
    let mut imported = 0;
    if let Some(records) = value.get("records").and_then(|r| r.as_array()) {
        for r in records {
            let id = r
                .get("id_internal")
                .and_then(|i| i.as_str())
                .unwrap_or_default();
            if id.is_empty() || crate::records::get(conn, id).is_some() {
                continue;
            }
            let rec = cendekia_sources::model::Record {
                id_internal: id.to_string(),
                kind: crate::records::kind_from(
                    r.get("kind").and_then(|k| k.as_str()).unwrap_or("other"),
                ),
                title: r
                    .get("title")
                    .and_then(|t| t.as_str())
                    .unwrap_or("Tanpa judul")
                    .to_string(),
                doi: r.get("doi").and_then(|d| d.as_str()).map(|s| s.to_string()),
                year: r.get("year").and_then(|y| y.as_i64()).map(|y| y as i32),
                venue: r
                    .get("venue")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                abstract_: r
                    .get("abstract")
                    .and_then(|a| a.as_str())
                    .map(|s| s.to_string()),
                urls: r
                    .get("urls_json")
                    .and_then(|u| u.as_str())
                    .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
                    .unwrap_or_default(),
                authors: r
                    .get("authors_json")
                    .and_then(|u| u.as_str())
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or_default(),
                fetched_at: r
                    .get("fetched_at")
                    .and_then(|f| f.as_i64())
                    .unwrap_or_else(cendekia_sources::model::cendekia_time_now),
                ..Default::default()
            };
            crate::records::upsert(conn, &rec)?;
            imported += 1;
        }
    }
    Ok(imported)
}

/// F53: wipe every user table (settings optionally kept), with VACUUM afterwards.
pub fn wipe_all(conn: &Connection, keep_settings: bool) -> rusqlite::Result<()> {
    const TABLES: &[&str] = &[
        "library_items",
        "collections",
        "item_collections",
        "tags",
        "item_tags",
        "files",
        "highlights",
        "notes",
        "note_links",
        "flashcards",
        "card_reviews",
        "matrix_projects",
        "matrix_columns",
        "matrix_cells",
        "saved_searches",
        "search_history",
        "seen_results",
        "alerts",
        "opportunity_feeds",
        "opportunities",
        "download_queue",
        "thesis_projects",
        "thesis_chapters",
        "thesis_meetings",
        "thesis_links",
        "checklists",
        "checklist_items",
        "retraction_checks",
        "link_checks",
        "http_cache",
        "record_sources",
        "records",
        "traffic_counters",
        "sources_status",
        "zotero_state",
        "file_cache",
    ];
    for t in TABLES {
        conn.execute(&format!("DELETE FROM {t}"), [])?;
    }
    conn.execute("DELETE FROM library_fts", [])?;
    conn.execute("DELETE FROM records_fts", [])?;
    conn.execute("DELETE FROM notes_fts", [])?;
    if !keep_settings {
        conn.execute("DELETE FROM settings_kv", [])?;
    }
    conn.execute_batch("VACUUM")?;
    Ok(())
}

// ── F54 QR chunking ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QrPart {
    pub index: u32,
    pub total: u32,
    pub checksum: String,
    pub payload: String,
}

/// Split a payload into ordered QR parts with per-part checksum and a bundle id.
pub fn qr_chunks(payload: &str, max_chars: usize) -> Vec<QrPart> {
    let chars: Vec<char> = payload.chars().collect();
    let max = max_chars.clamp(64, 1800);
    let total = chars.len().div_ceil(max).max(1) as u32;
    let mut out = Vec::new();
    for (i, chunk) in chars.chunks(max).enumerate() {
        let s: String = chunk.iter().collect();
        let checksum = format!("{:08x}", crc32(s.as_bytes()));
        out.push(QrPart {
            index: i as u32,
            total,
            checksum,
            payload: s,
        });
    }
    out
}

/// Verify and reassemble QR parts; returns the joined payload or an error naming the bad part.
pub fn qr_join(parts: &[QrPart]) -> Result<String, String> {
    let total = parts.first().map(|p| p.total).unwrap_or(0);
    if parts.len() != total as usize || total == 0 {
        return Err(format!(
            "Bagian QR belum lengkap: {} dari {}",
            parts.len(),
            total
        ));
    }
    let mut sorted = parts.to_vec();
    sorted.sort_by_key(|p| p.index);
    for (i, p) in sorted.iter().enumerate() {
        if p.index as usize != i {
            return Err(format!("Bagian QR {} hilang.", i + 1));
        }
        let checksum = format!("{:08x}", crc32(p.payload.as_bytes()));
        if checksum != p.checksum {
            return Err(format!("Checksum bagian {} tidak cocok.", i + 1));
        }
    }
    Ok(sorted.into_iter().map(|p| p.payload).collect())
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for b in data {
        crc ^= *b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use cendekia_sources::model::{Kind, Record};

    #[test]
    fn exports_zip_with_data_json() {
        let c = cendekia_store::open_memory().unwrap();
        let mut r = Record::new("x", Kind::Article, "T");
        r.compute_id();
        crate::library::add(&c, &r).unwrap();
        let zip = export_zip(&c, vec![("a.pdf".into(), b"%PDF-1.4".to_vec())]);
        let mut archive = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
        assert!(archive.by_name("data.json").is_ok());
        assert!(archive.by_name("files/a.pdf").is_ok());
    }

    /// An exported bundle is a durable artifact: someone can open it a year later. It has
    /// to name the version that actually wrote it, and that version has to be the same one
    /// the UI and the User-Agent report. Nothing compared these before, and they drifted
    /// through two releases.
    #[test]
    fn exported_bundle_names_the_running_version() {
        let c = cendekia_store::open_memory().unwrap();
        let bundle = build_export(&c);
        assert_eq!(bundle.app_version, cendekia_sources::http::VERSION);
        assert!(
            !bundle.app_version.is_empty(),
            "an unversioned export cannot be diagnosed later"
        );
        assert_eq!(
            bundle.app_version.split('.').count(),
            3,
            "expected a semver, got {:?}",
            bundle.app_version
        );
    }

    #[test]
    fn wipe_removes_library_but_keeps_settings_when_asked() {
        let c = cendekia_store::open_memory().unwrap();
        let mut r = Record::new("x", Kind::Article, "T");
        r.compute_id();
        crate::library::add(&c, &r).unwrap();
        crate::writing::kv_set(&c, "theme", "dark").unwrap();
        wipe_all(&c, true).unwrap();
        assert!(crate::library::list(&c, None, None, None, false).is_empty());
        assert_eq!(crate::writing::kv_get(&c, "theme").as_deref(), Some("dark"));
    }

    #[test]
    fn share_bundle_roundtrip() {
        let v = serde_json::json!({"a": 1, "b": ["x"]});
        let bytes = share_bundle(&v);
        let back = read_share_bundle(&bytes).unwrap();
        assert_eq!(v, back);
    }

    #[test]
    fn qr_chunks_roundtrip_and_detect_corruption() {
        let payload = "x".repeat(3000);
        let parts = qr_chunks(&payload, 500);
        assert_eq!(parts.len(), 6);
        assert_eq!(qr_join(&parts).unwrap(), payload);
        let mut bad = parts.clone();
        bad[2].payload.push('!');
        assert!(qr_join(&bad).is_err());
        let incomplete = &parts[..3];
        assert!(qr_join(incomplete).is_err());
    }

    #[test]
    fn import_preview_counts_duplicates() {
        let c = cendekia_store::open_memory().unwrap();
        let v = serde_json::json!({"records": [{"id_internal": "a", "title": "T", "kind": "article"}, {"id_internal": "a", "title": "T2"}]});
        let p = preview_import(&c, &v);
        assert_eq!(p.records, 2);
        import_records(&c, &v).unwrap();
        let p2 = preview_import(&c, &v);
        assert_eq!(p2.duplicates_skipped, 2);
    }
}
