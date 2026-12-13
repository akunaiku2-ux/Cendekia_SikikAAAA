//! Keyed HTTP cache on top of the app SQLite file (WAL). TTL by kind:
//! metadata 7 days, citation counts 24 h, retractions 24 h, statistics 30 days.

use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{Error, Result};

pub const TTL_METADATA: i64 = 7 * 24 * 3600;
pub const TTL_CITATIONS: i64 = 24 * 3600;
pub const TTL_RETRACTION: i64 = 24 * 3600;
pub const TTL_STATS: i64 = 30 * 24 * 3600;
pub const TTL_SHORT: i64 = 3600;

#[derive(Debug, Clone)]
pub struct CacheEntry {
    pub body: Vec<u8>,
    pub stored_at: i64,
    pub etag: Option<String>,
}

/// Shared SQLite-backed cache. Cloning is cheap (Arc inside).
#[derive(Clone)]
pub struct HttpCache {
    conn: Arc<Mutex<Connection>>,
}

impl HttpCache {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }

    pub fn get(&self, key: &str, now: i64) -> Option<CacheEntry> {
        let conn = self.conn.lock().ok()?;
        let row = conn
            .query_row(
                "SELECT body, stored_at, ttl_secs, etag FROM http_cache WHERE cache_key = ?1",
                params![key],
                |r| {
                    Ok((
                        r.get::<_, Vec<u8>>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<String>>(3)?,
                    ))
                },
            )
            .optional()
            .ok()??;
        if now - row.1 <= row.2 {
            Some(CacheEntry {
                body: row.0,
                stored_at: row.1,
                etag: row.3,
            })
        } else {
            None
        }
    }

    pub fn put(
        &self,
        key: &str,
        url: &str,
        body: &[u8],
        ttl_secs: i64,
        etag: Option<&str>,
        now: i64,
    ) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| Error::Db("cache lock".into()))?;
        conn.execute(
            "INSERT INTO http_cache(cache_key, url, stored_at, ttl_secs, body, etag)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(cache_key) DO UPDATE SET stored_at=excluded.stored_at, ttl_secs=excluded.ttl_secs,
             body=excluded.body, etag=excluded.etag",
            params![key, url, now, ttl_secs, body, etag],
        )?;
        Ok(())
    }

    pub fn purge_expired(&self, now: i64) -> Result<usize> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| Error::Db("cache lock".into()))?;
        let n = conn.execute(
            "DELETE FROM http_cache WHERE ?1 - stored_at > ttl_secs",
            params![now],
        )?;
        Ok(n)
    }

    pub fn clear(&self) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| Error::Db("cache lock".into()))?;
        conn.execute("DELETE FROM http_cache", [])?;
        Ok(())
    }

    /// Enforce a byte budget by evicting least-recently-stored rows.
    pub fn trim_to_budget(&self, max_bytes: i64) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| Error::Db("cache lock".into()))?;
        let size: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(LENGTH(body)), 0) FROM http_cache",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if size > max_bytes {
            conn.execute(
                "DELETE FROM http_cache WHERE cache_key IN (
                    SELECT cache_key FROM http_cache ORDER BY stored_at ASC
                    LIMIT (SELECT COUNT(*) FROM http_cache) / 2)",
                [],
            )?;
        }
        Ok(())
    }

    pub fn stats(&self) -> Result<(i64, i64)> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| Error::Db("cache lock".into()))?;
        let row = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(LENGTH(body)), 0) FROM http_cache",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(row)
    }
}

/// File-backed download cache for F45 (resumable, keyed by URL hash).
pub fn download_path(dir: &std::path::Path, url: &str) -> std::path::PathBuf {
    let hash = crate::model::short_hash(url);
    let ext = if url.to_ascii_lowercase().contains(".pdf") {
        "pdf"
    } else {
        "bin"
    };
    dir.join(format!("dl-{hash}.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem_cache() -> HttpCache {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE http_cache(cache_key TEXT PRIMARY KEY, url TEXT NOT NULL, stored_at INTEGER NOT NULL,
             ttl_secs INTEGER NOT NULL, body BLOB NOT NULL, etag TEXT);",
        )
        .unwrap();
        HttpCache::new(Arc::new(Mutex::new(conn)))
    }

    #[test]
    fn stores_and_expires() {
        let c = mem_cache();
        c.put("k", "https://x", b"{}", 100, None, 1_000).unwrap();
        assert!(c.get("k", 1_050).is_some());
        assert!(c.get("k", 1_101).is_none());
    }
}
