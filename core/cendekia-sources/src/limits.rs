//! Token-bucket rate limiting per host plus a per-host circuit breaker.
//! Both are deterministic, time-injected units that are unit-tested.

use std::collections::HashMap;
use std::sync::Mutex;

/// Token bucket: refill `refill_per_sec`, capacity `burst`.
#[derive(Debug, Clone)]
pub struct TokenBucket {
    tokens: f64,
    capacity: f64,
    refill_per_sec: f64,
    last_refill_ms: i64,
}

impl TokenBucket {
    pub fn new(capacity: f64, refill_per_sec: f64, now_ms: i64) -> Self {
        Self {
            tokens: capacity,
            capacity,
            refill_per_sec,
            last_refill_ms: now_ms,
        }
    }

    fn refill(&mut self, now_ms: i64) {
        let dt = ((now_ms - self.last_refill_ms).max(0) as f64) / 1000.0;
        self.tokens = (self.tokens + dt * self.refill_per_sec).min(self.capacity);
        self.last_refill_ms = now_ms;
    }

    /// Try to take one token. Returns milliseconds to wait when empty.
    pub fn try_take(&mut self, now_ms: i64) -> Option<u64> {
        self.refill(now_ms);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            None
        } else {
            let need = (1.0 - self.tokens) / self.refill_per_sec * 1000.0;
            Some(need.ceil() as u64)
        }
    }
}

#[derive(Debug)]
struct HostState {
    bucket: TokenBucket,
    consecutive_failures: u32,
    open_until_ms: i64,
}

/// Per-host limiter + breaker. Hosts not configured fall back to a polite default.
pub struct Limiters {
    hosts: Mutex<HashMap<String, HostState>>,
    defaults: Mutex<HashMap<String, (f64, f64)>>,
    fallback: (f64, f64),
}

impl Limiters {
    pub fn new(fallback_capacity: f64, fallback_refill: f64) -> Self {
        Self {
            hosts: Mutex::new(HashMap::new()),
            defaults: Mutex::new(HashMap::new()),
            fallback: (fallback_capacity, fallback_refill),
        }
    }

    pub fn set_host_rate(&self, host: &str, capacity: f64, refill_per_sec: f64) {
        if let Ok(mut d) = self.defaults.lock() {
            d.insert(host.to_ascii_lowercase(), (capacity, refill_per_sec));
        }
    }

    fn rate_for(&self, host: &str) -> (f64, f64) {
        self.defaults
            .lock()
            .ok()
            .and_then(|d| d.get(&host.to_ascii_lowercase()).copied())
            .unwrap_or(self.fallback)
    }

    /// Check breaker + take a token. Err carries remaining wait/until.
    pub fn acquire(&self, host: &str, now_ms: i64) -> Result<(), Waited> {
        let mut map = self.hosts.lock().map_err(|_| Waited::Wait(50))?;
        let (cap, refill) = self.rate_for(host);
        let st = map
            .entry(host.to_ascii_lowercase())
            .or_insert_with(|| HostState {
                bucket: TokenBucket::new(cap, refill, now_ms),
                consecutive_failures: 0,
                open_until_ms: 0,
            });
        if st.open_until_ms > now_ms {
            return Err(Waited::Open {
                until_ms: st.open_until_ms,
            });
        }
        match st.bucket.try_take(now_ms) {
            None => Ok(()),
            Some(ms) => Err(Waited::Wait(ms)),
        }
    }

    pub fn record_success(&self, host: &str) {
        if let Ok(mut map) = self.hosts.lock() {
            if let Some(st) = map.get_mut(&host.to_ascii_lowercase()) {
                st.consecutive_failures = 0;
                st.open_until_ms = 0;
            }
        }
    }

    /// Three consecutive failures open the breaker for 5 minutes.
    pub fn record_failure(&self, host: &str, now_ms: i64) {
        if let Ok(mut map) = self.hosts.lock() {
            let (cap, refill) = self.rate_for(host);
            let st = map
                .entry(host.to_ascii_lowercase())
                .or_insert_with(|| HostState {
                    bucket: TokenBucket::new(cap, refill, now_ms),
                    consecutive_failures: 0,
                    open_until_ms: 0,
                });
            st.consecutive_failures += 1;
            if st.consecutive_failures >= 3 {
                st.open_until_ms = now_ms + 5 * 60 * 1000;
                st.consecutive_failures = 0;
            }
        }
    }

    pub fn is_open(&self, host: &str, now_ms: i64) -> bool {
        self.hosts
            .lock()
            .ok()
            .and_then(|m| {
                m.get(&host.to_ascii_lowercase())
                    .map(|s| s.open_until_ms > now_ms)
            })
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Waited {
    Wait(u64),
    Open { until_ms: i64 },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_allows_burst_then_waits() {
        let mut b = TokenBucket::new(2.0, 1.0, 0);
        assert!(b.try_take(0).is_none());
        assert!(b.try_take(0).is_none());
        let wait = b.try_take(0).unwrap();
        assert_eq!(wait, 1000);
        assert!(b.try_take(1000).is_none());
    }

    #[test]
    fn breaker_opens_after_three_failures() {
        let l = Limiters::new(100.0, 100.0);
        for _ in 0..3 {
            l.record_failure("example.org", 10_000);
        }
        assert!(l.is_open("example.org", 20_000));
        assert!(!l.is_open("example.org", 10_000 + 5 * 60 * 1000 + 1));
    }
}
