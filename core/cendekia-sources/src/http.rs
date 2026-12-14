//! Construction of the shared HTTP client. All network access in Cendekia flows
//! through this module: one client, one User-Agent policy, size and redirect limits.

use std::time::Duration;

use crate::error::{Error, Result};

/// Version shown in the User-Agent. Kept in sync with the Android `versionName`.
/// `release.yml` runs `tools/ci/check_version.py`, which fails the tag build when these
/// disagree, so the two cannot drift apart silently again.
pub const VERSION: &str = "1.0.2";
/// Repository URL used in the polite User-Agent.
pub const REPO: &str = "https://github.com/akunaiku2-ux/Cendekia_SikikAAAA";

/// Network policy shared by every provider.
#[derive(Debug, Clone)]
pub struct NetPolicy {
    pub user_agent: String,
    pub connect_timeout: Duration,
    pub total_timeout: Duration,
    pub max_response_bytes: usize,
    pub max_redirects: usize,
    /// When true, only HTTPS requests are allowed.
    pub https_only: bool,
}

impl Default for NetPolicy {
    fn default() -> Self {
        Self {
            user_agent: format!("Cendekia/{VERSION} (+{REPO})"),
            connect_timeout: Duration::from_secs(6),
            total_timeout: Duration::from_secs(12),
            max_response_bytes: 24 * 1024 * 1024,
            max_redirects: 5,
            https_only: true,
        }
    }
}

impl NetPolicy {
    /// Honest User-Agent that adds the user's own mailto when the polite-pool email is set.
    pub fn with_contact(mut self, email: Option<&str>, custom_ua: Option<&str>) -> Self {
        if let Some(ua) = custom_ua {
            if !ua.trim().is_empty() {
                self.user_agent = ua.trim().to_string();
                return self.with_mailto(email);
            }
        }
        self.user_agent = format!("Cendekia/{VERSION} (+{REPO})");
        self.with_mailto(email)
    }

    fn with_mailto(mut self, email: Option<&str>) -> Self {
        if let Some(e) = email {
            let e = e.trim();
            if e.contains('@') {
                self.user_agent = format!("{} mailto:{e}", self.user_agent);
            }
        }
        self
    }
}

/// Build the single reqwest client used by the whole app.
pub fn build_client(policy: &NetPolicy) -> Result<reqwest::Client> {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        reqwest::header::USER_AGENT,
        reqwest::header::HeaderValue::from_str(&policy.user_agent)
            .map_err(|e| Error::Config(format!("invalid user agent: {e}")))?,
    );
    headers.insert(
        reqwest::header::ACCEPT,
        reqwest::header::HeaderValue::from_static(
            "application/json, application/xml, text/xml, */*",
        ),
    );
    let client = reqwest::Client::builder()
        .default_headers(headers)
        .connect_timeout(policy.connect_timeout)
        .timeout(policy.total_timeout)
        .redirect(reqwest::redirect::Policy::limited(policy.max_redirects))
        .gzip(true)
        .brotli(true)
        .https_only(policy.https_only)
        .build()
        .map_err(|e| Error::Network(e.to_string()))?;
    Ok(client)
}

/// Cheap content sniffing so a captured HTML error page is never stored as data.
pub fn looks_like_html(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    let s = String::from_utf8_lossy(head).to_ascii_lowercase();
    s.contains("<!doctype html") || s.contains("<html")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every provider request identifies itself with this string. If `VERSION` lags the
    /// release, remote servers see a version that does not exist -- and the polite-pool
    /// operators that ask for an honest User-Agent have no way to tell.
    #[test]
    fn user_agent_advertises_the_crate_version() {
        let ua = NetPolicy::default().user_agent;
        assert!(ua.starts_with(&format!("Cendekia/{VERSION}")), "got {ua:?}");
        assert!(
            ua.contains(REPO),
            "the repository is part of the politeness contract"
        );
        assert!(
            VERSION.split('.').count() == 3,
            "VERSION should have three components, got {VERSION:?}"
        );
        assert!(
            VERSION.chars().all(|c| c.is_ascii_digit() || c == '.'),
            "VERSION should be a bare semver with no suffix, got {VERSION:?}"
        );
    }

    /// A user-supplied UA replaces the default entirely, but must not lose the mailto.
    #[test]
    fn custom_user_agent_still_gets_the_contact() {
        let p = NetPolicy::default().with_contact(Some("a@b.id"), Some("MyClient/9"));
        assert!(p.user_agent.starts_with("MyClient/9"));
        assert!(p.user_agent.contains("mailto:a@b.id"));
    }

    #[test]
    fn user_agent_adds_mailto_only_when_valid() {
        let p = NetPolicy::default().with_contact(Some("a@b.id"), None);
        assert!(p.user_agent.contains("mailto:a@b.id"));
        let p = NetPolicy::default().with_contact(Some("not-an-email"), None);
        assert!(!p.user_agent.contains("mailto"));
    }
}
