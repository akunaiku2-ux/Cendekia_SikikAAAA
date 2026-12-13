//! Fan-out across providers with per-provider status streaming. Results are emitted as
//! soon as a provider settles. A provider that fails or times out never blocks the rest.

use std::sync::Arc;
use std::time::Duration;

use cendekia_sources::ctx::Ctx;
use cendekia_sources::error::Error;
use cendekia_sources::model::{Kind, Record};
use cendekia_sources::provider::{Provider, ProviderState, Query, StatusEvent};
use futures::stream::FuturesUnordered;
use futures::StreamExt;

pub struct FanoutRequest {
    pub query: Query,
    /// Provider ids to use; empty means "all suitable" (filtered by kinds).
    pub enabled: Vec<String>,
    pub priority: Vec<String>,
    pub per_provider_timeout: Duration,
}

pub struct ProviderResult {
    pub provider: String,
    pub status: StatusEvent,
    pub records: Vec<Record>,
}

pub fn suitable(provider: &dyn Provider, kinds: &[Kind], wanted: &str) -> bool {
    if !wanted.is_empty() && !provider.id().contains(wanted) {
        return false;
    }
    if kinds.is_empty() {
        return true;
    }
    kinds.iter().any(|k| provider.kinds().contains(k))
}

/// Run all providers concurrently, calling `on_result` as each finishes.
pub async fn run<F>(
    providers: Vec<Arc<dyn Provider>>,
    req: FanoutRequest,
    ctx: Ctx,
    mut on_result: F,
) where
    F: FnMut(ProviderResult),
{
    let mut futs = FuturesUnordered::new();
    for p in providers {
        let id = p.id().to_string();
        if !req.enabled.is_empty() && !req.enabled.iter().any(|e| *e == id) {
            on_result(ProviderResult {
                provider: id,
                status: StatusEvent {
                    provider: String::new(),
                    state: ProviderState::Disabled,
                    count: 0,
                    message: None,
                },
                records: vec![],
            });
            continue;
        }
        if !p.ready(&ctx) {
            on_result(ProviderResult {
                provider: id.clone(),
                status: StatusEvent {
                    provider: id,
                    state: ProviderState::KeyMissing,
                    count: 0,
                    message: p.key_service().map(|s| s.to_string()),
                },
                records: vec![],
            });
            continue;
        }
        let query = req.query.clone();
        let ctx2 = ctx.clone();
        let timeout = req.per_provider_timeout;
        futs.push(async move {
            let fut = p.search(&query, &ctx2);
            match tokio::time::timeout(timeout, fut).await {
                Ok(Ok(records)) => (p.id().to_string(), Ok(records)),
                Ok(Err(e)) => (p.id().to_string(), Err(e)),
                Err(_) => (p.id().to_string(), Err(Error::Timeout)),
            }
        });
        let _ = &req.priority;
    }
    while let Some((provider, outcome)) = futs.next().await {
        let (status, records) = match outcome {
            Ok(records) => (
                StatusEvent {
                    provider: provider.clone(),
                    state: ProviderState::Ok,
                    count: records.len() as u32,
                    message: None,
                },
                records,
            ),
            Err(e) => (
                StatusEvent {
                    provider: provider.clone(),
                    state: match e {
                        Error::Timeout => ProviderState::Timeout,
                        _ => ProviderState::Error,
                    },
                    count: 0,
                    message: Some(e.code().to_string()),
                },
                vec![],
            ),
        };
        on_result(ProviderResult {
            provider,
            status,
            records,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use cendekia_sources::error::Result;
    use cendekia_sources::provider::{Cap, Caps, Ident};

    struct Fake {
        id: &'static str,
        delay_ms: u64,
        fail: bool,
    }

    #[async_trait]
    impl Provider for Fake {
        fn id(&self) -> &'static str {
            self.id
        }
        fn kinds(&self) -> &'static [Kind] {
            &[Kind::Article]
        }
        fn capabilities(&self) -> Caps {
            &[Cap::Search]
        }
        async fn search(&self, q: &Query, _ctx: &Ctx) -> Result<Vec<Record>> {
            tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
            if self.fail {
                return Err(Error::Network("boom".into()));
            }
            Ok(vec![Record::new(self.id, Kind::Article, q.full_text())])
        }
        async fn lookup(&self, _i: &Ident, _c: &Ctx) -> Result<Option<Record>> {
            Ok(None)
        }
    }

    #[tokio::test]
    async fn yields_results_per_provider_and_isolates_failures() {
        use cendekia_sources::cache::HttpCache;
        use cendekia_sources::ctx::UserKeys;
        use cendekia_sources::http::NetPolicy;
        use cendekia_sources::limits::Limiters;
        use rusqlite::Connection;
        use std::sync::Mutex;
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE http_cache(cache_key TEXT PRIMARY KEY, url TEXT NOT NULL, stored_at INTEGER NOT NULL, ttl_secs INTEGER NOT NULL, body BLOB NOT NULL, etag TEXT);").unwrap();
        let cache = HttpCache::new(Arc::new(Mutex::new(conn)));
        let ctx = Ctx::new(
            reqwest::Client::new(),
            cache,
            Arc::new(Limiters::new(10.0, 10.0)),
            Arc::new(UserKeys::default()),
            Arc::new(NetPolicy::default()),
        );
        let providers: Vec<Arc<dyn Provider>> = vec![
            Arc::new(Fake {
                id: "fast",
                delay_ms: 5,
                fail: false,
            }),
            Arc::new(Fake {
                id: "slow",
                delay_ms: 300,
                fail: true,
            }),
        ];
        let mut states = Vec::new();
        let req = FanoutRequest {
            query: Query::default(),
            enabled: vec![],
            priority: vec![],
            per_provider_timeout: Duration::from_millis(100),
        };
        run(providers, req, ctx, |r| states.push(r.status.state)).await;
        assert!(states.contains(&ProviderState::Ok));
        assert!(states.contains(&ProviderState::Timeout));
    }
}
