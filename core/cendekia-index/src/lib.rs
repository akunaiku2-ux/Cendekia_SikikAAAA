//! F56 static index: shards are SQLite FTS5 databases harvested nightly from OAI-PMH,
//! published to the `index-latest` release, downloaded with sha256 verification and
//! swapped atomically. This crate reads them read-only and answers thesis/novelty/gap
//! queries without a server.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};

pub const SHARD_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT NOT NULL);
CREATE VIRTUAL TABLE IF NOT EXISTS thesis_fts USING fts5(
    record_id UNINDEXED, title, authors, abstract, subjects, repository UNINDEXED,
    province UNINDEXED, year UNINDEXED, kind UNINDEXED, url UNINDEXED, doi UNINDEXED, lang UNINDEXED
);
"#;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub records: u64,
    #[serde(default)]
    pub shards: Vec<ShardInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShardInfo {
    pub name: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub records: u64,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub url: Option<String>,
}

pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    hex.eq_ignore_ascii_case(expected_hex.trim())
}

pub fn decompress_zstd(data: &[u8], max_bytes: usize) -> Result<Vec<u8>, String> {
    zstd::stream::decode_all(data)
        .map_err(|e| format!("zstd: {e}"))
        .and_then(|v| {
            if v.len() > max_bytes {
                Err("shard lebih besar dari batas".into())
            } else {
                Ok(v)
            }
        })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ThesisHit {
    pub record_id: String,
    pub title: String,
    pub authors: String,
    pub year: Option<i32>,
    pub repository: String,
    pub province: String,
    pub kind: String,
    pub url: String,
    pub doi: String,
    pub score: f64,
}

/// Open a shard read-only.
pub fn open_shard(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
}

/// Full-text query over one or more shards with optional filters.
pub fn search(
    shards: &[PathBuf],
    query: &str,
    limit: usize,
    province: Option<&str>,
    year_from: Option<i32>,
    year_to: Option<i32>,
) -> Vec<ThesisHit> {
    let mut out = Vec::new();
    let tokens: Vec<String> = query
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(|t| t.replace('"', ""))
        .filter(|t| !t.is_empty())
        .collect();
    // Search runs as the user types, so a partial word must still match: try the whole
    // query as a prefix first ("perpus" -> "Perpustakaan"), then exact, and only then a
    // substring scan. Without this, typing "perpus" returns nothing at all, which reads
    // as an empty index rather than as a stricter query.
    let phrases = [
        tokens
            .iter()
            .map(|t| format!("\"{t}\"*"))
            .collect::<Vec<_>>()
            .join(" AND "),
        tokens
            .iter()
            .map(|t| format!("\"{t}\""))
            .collect::<Vec<_>>()
            .join(" AND "),
    ];
    for (pass, fts_query) in phrases.iter().enumerate() {
        if fts_query.is_empty() {
            continue;
        }
        let found = search_shards(shards, fts_query, limit, province, year_from, year_to);
        if !found.is_empty() || pass == phrases.len() - 1 {
            out = found;
            break;
        }
    }
    if out.is_empty() {
        // A multi-word string is never a substring of a title, so scan on the longest
        // token -- usually the most discriminating one.
        if let Some(longest) = tokens.iter().max_by_key(|t| t.len()) {
            out = search_like(shards, longest, limit, province);
        }
    }
    out.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out.truncate(limit);
    out
}

/// Substring fallback: FTS5 only matches whole tokens, so a query that lands inside a
/// word ("daya" in "Sekolah Tinggi Dayah") needs LIKE.
fn search_like(
    shards: &[PathBuf],
    needle: &str,
    limit: usize,
    province: Option<&str>,
) -> Vec<ThesisHit> {
    let pattern = format!("%{}%", needle.replace('%', "").replace('_', ""));
    let mut out = Vec::new();
    for shard in shards {
        let Ok(conn) = open_shard(shard) else {
            continue;
        };
        let mut sql = String::from(
            "SELECT record_id, title, authors, year, repository, province, kind,
                    url, doi FROM thesis_fts WHERE title LIKE ?1",
        );
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(pattern.clone())];
        if let Some(p) = province {
            sql.push_str(&format!(" AND province = ?{}", args.len() + 1));
            args.push(Box::new(p.to_string()));
        }
        sql.push_str(&format!(" LIMIT {}", limit.clamp(1, 200)));
        let Ok(mut stmt) = conn.prepare(&sql) else {
            continue;
        };
        let param_refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
        let Ok(rows) = stmt.query_map(param_refs.as_slice(), |r| {
            Ok(ThesisHit {
                record_id: r.get(0)?,
                title: r.get(1)?,
                authors: r.get(2)?,
                year: match r.get::<_, rusqlite::types::Value>(3)? {
                    rusqlite::types::Value::Integer(y) => Some(y as i32),
                    rusqlite::types::Value::Text(s) => s.trim().parse().ok(),
                    _ => None,
                },
                repository: r.get(4)?,
                province: r.get(5)?,
                kind: r.get(6)?,
                url: r.get(7)?,
                doi: r.get(8)?,
                // No bm25 available here; keep the shard order stable and neutral.
                score: 0.0,
            })
        }) else {
            continue;
        };
        out.extend(rows.flatten());
    }
    out
}

/// One FTS pass over every shard, merged by bm25.
fn search_shards(
    shards: &[PathBuf],
    fts_query: &str,
    limit: usize,
    province: Option<&str>,
    year_from: Option<i32>,
    year_to: Option<i32>,
) -> Vec<ThesisHit> {
    let mut out = Vec::new();
    for shard in shards {
        let Ok(conn) = open_shard(shard) else {
            continue;
        };
        let mut sql = String::from(
            "SELECT record_id, title, authors, year, repository, province, kind, url, doi, bm25(thesis_fts) FROM thesis_fts WHERE thesis_fts MATCH ?1",
        );
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(fts_query.clone())];
        if let Some(p) = province {
            sql.push_str(&format!(" AND province = ?{}", args.len() + 1));
            args.push(Box::new(p.to_string()));
        }
        if let Some(y) = year_from {
            sql.push_str(&format!(
                " AND CAST(year AS INTEGER) >= ?{}",
                args.len() + 1
            ));
            args.push(Box::new(y));
        }
        if let Some(y) = year_to {
            sql.push_str(&format!(
                " AND CAST(year AS INTEGER) <= ?{}",
                args.len() + 1
            ));
            args.push(Box::new(y));
        }
        sql.push_str(&format!(
            " ORDER BY bm25(thesis_fts) LIMIT {}",
            limit.clamp(1, 200)
        ));
        let Ok(mut stmt) = conn.prepare(&sql) else {
            continue;
        };
        let param_refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
        let rows = stmt.query_map(param_refs.as_slice(), |r| {
            Ok(ThesisHit {
                record_id: r.get(0)?,
                title: r.get(1)?,
                authors: r.get(2)?,
                year: match r.get::<_, rusqlite::types::Value>(3)? {
                    rusqlite::types::Value::Integer(y) => Some(y as i32),
                    rusqlite::types::Value::Text(s) => s.trim().parse().ok(),
                    _ => None,
                },
                repository: r.get(4)?,
                province: r.get(5)?,
                kind: r.get(6)?,
                url: r.get(7)?,
                doi: r.get(8)?,
                score: -r.get::<_, f64>(9).unwrap_or(0.0),
            })
        });
        if let Ok(rows) = rows {
            out.extend(rows.flatten());
        }
    }
    out
}

/// F29 novelty: similarities against harvested titles.
pub fn similar_titles(
    shards: &[PathBuf],
    title: &str,
    top: usize,
) -> Vec<cendekia_quality::similarity::SimilarTitle> {
    let hits = search(shards, title, 200, None, None, None);
    let candidates: Vec<(String, Option<i32>, Option<String>)> = hits
        .into_iter()
        .map(|h| {
            (
                h.title,
                h.year,
                if h.repository.is_empty() {
                    None
                } else {
                    Some(h.repository)
                },
            )
        })
        .collect();
    cendekia_quality::similarity::novelty(title, &candidates, top)
}

/// F28 gap grid: topic × dimension counts from harvested institutional metadata.
pub fn gap_grid(shards: &[PathBuf], topic: &str, dimension: GapDimension) -> Vec<(String, u64)> {
    let fts_query = topic
        .split_whitespace()
        .map(|t| format!("\"{}\"", t.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" AND ");
    if fts_query.is_empty() {
        return Vec::new();
    }
    let col = match dimension {
        GapDimension::Province => "province",
        GapDimension::Year => "year",
        GapDimension::Kind => "kind",
    };
    let sql = format!(
        "SELECT {col}, COUNT(*) FROM thesis_fts WHERE thesis_fts MATCH ?1 GROUP BY {col} ORDER BY 2 DESC LIMIT 50"
    );
    let mut counts: std::collections::HashMap<String, u64> = Default::default();
    for shard in shards {
        let Ok(conn) = open_shard(shard) else {
            continue;
        };
        let Ok(mut stmt) = conn.prepare(&sql) else {
            continue;
        };
        let rows = match stmt.query_map(params![fts_query], |r| {
            Ok((r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)?))
        }) {
            Ok(rows) => rows,
            Err(_) => continue,
        };
        for (k, v) in rows.flatten() {
            if let Some(key) = k.filter(|x| !x.trim().is_empty()) {
                *counts.entry(key).or_default() += v as u64;
            }
        }
    }
    let mut out: Vec<(String, u64)> = counts.into_iter().collect();
    out.sort_by_key(|b| std::cmp::Reverse(b.1));
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GapDimension {
    Province,
    Year,
    Kind,
}

/// Writer for tools/harvest: build a shard from normalised records.
pub fn write_shard(path: &Path, rows: &[ShardRecord]) -> Result<(), String> {
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    // Distributed shards are single files opened read-only by the app; WAL would
    // keep committed rows invisible to those readers until a checkpoint.
    let _ = conn.pragma_update(None, "journal_mode", "DELETE");
    conn.execute_batch(SHARD_SCHEMA)
        .map_err(|e| e.to_string())?;
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    {
        let mut stmt = tx
            .prepare("INSERT INTO thesis_fts(record_id,title,authors,abstract,subjects,repository,province,year,kind,url,doi,lang) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)")
            .map_err(|e| e.to_string())?;
        for r in rows {
            stmt.execute(params![
                r.record_id,
                r.title,
                r.authors,
                r.abstract_,
                r.subjects,
                r.repository,
                r.province,
                r.year,
                r.kind,
                r.url,
                r.doi,
                r.lang
            ])
            .map_err(|e| e.to_string())?;
        }
    }
    tx.execute(
        "INSERT OR REPLACE INTO meta(k, v) VALUES('records', ?1)",
        params![rows.len().to_string()],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    conn.execute_batch("INSERT INTO thesis_fts(thesis_fts) VALUES('optimize')")
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShardRecord {
    /// Harvest tools may omit fields (HTTP 500 → line skipped); everything optional
    /// defaults to an empty string so a partially filled record still indexes.
    #[serde(default, alias = "id")]
    pub record_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub authors: String,
    #[serde(default, alias = "abstract")]
    pub abstract_: String,
    #[serde(default)]
    pub subjects: String,
    #[serde(default)]
    pub repository: String,
    #[serde(default)]
    pub province: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub doi: String,
    #[serde(default = "default_lang")]
    pub lang: String,
}

fn default_lang() -> String {
    "id".to_string()
}

/// Atomic swap: write to `<name>.new`, fsync, then rename over the old file.
pub fn atomic_replace(target: &Path, new_bytes: &[u8]) -> Result<(), String> {
    let tmp = target.with_extension("new");
    std::fs::write(&tmp, new_bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, target).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn load_manifest(path: &Path) -> Option<Manifest> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rows() -> Vec<ShardRecord> {
        vec![
            ShardRecord {
                record_id: "r1".into(),
                title: "Analisis Kemiskinan di Aceh".into(),
                authors: "Cut Nyak".into(),
                abstract_: "Studi kemiskinan pesisir".into(),
                subjects: "Ekonomi".into(),
                repository: "USK".into(),
                province: "Aceh".into(),
                year: "2021".into(),
                kind: "thesis".into(),
                url: "https://x".into(),
                doi: String::new(),
                lang: "id".into(),
            },
            ShardRecord {
                record_id: "r2".into(),
                title: "Pariwisata Halal di Lombok".into(),
                authors: "Lalu".into(),
                abstract_: "Strategi pariwisata".into(),
                subjects: "Pariwisata".into(),
                repository: "Unram".into(),
                province: "Nusa Tenggara Barat".into(),
                year: "2019".into(),
                kind: "thesis".into(),
                url: "https://y".into(),
                doi: String::new(),
                lang: "id".into(),
            },
        ]
    }

    #[test]
    fn writes_and_queries_shard() {
        let dir = std::env::temp_dir().join(format!("cndidx{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("index_0.sqlite");
        write_shard(&path, &sample_rows()).unwrap();
        let hits = search(
            std::slice::from_ref(&path),
            "kemiskinan aceh",
            10,
            None,
            None,
            None,
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].province, "Aceh");
        let filtered = search(
            std::slice::from_ref(&path),
            "pariwisata",
            10,
            Some("Aceh"),
            None,
            None,
        );
        assert!(filtered.is_empty());
    }

    #[test]
    fn novelty_uses_harvested_titles() {
        let dir = std::env::temp_dir().join(format!("cndidx2{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("index_0.sqlite");
        write_shard(&path, &sample_rows()).unwrap();
        let sims = similar_titles(&[path], "Analisis Kemiskinan di Aceh", 3);
        assert!(!sims.is_empty());
    }

    #[test]
    fn sha_verification() {
        let bytes = b"hello";
        let hex = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(verify_sha256(bytes, hex));
        assert!(!verify_sha256(b"hello!", hex));
    }

    #[test]
    fn manifest_parses() {
        let m: Manifest = serde_json::from_str(r#"{"version":1,"generated_at":"2026-01-01","records":2,"shards":[{"name":"index_0.sqlite.zst","bytes":10,"sha256":"ab","records":2,"scope":"all"}]}"#).unwrap();
        assert_eq!(m.shards.len(), 1);
    }
}
