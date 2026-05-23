//! The read-only Zendesk HTTP client.
//!
//! This is the single choke point for talking to Zendesk and the structural
//! heart of the read-only guarantee (RQ-003): the only public request method is
//! [`ZendeskClient::get`]. No `post`/`put`/`delete` exists anywhere, so a
//! mutating call is *not expressible* in the source.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::config::{Config, Redacted};
use crate::error::ZendeskError;

/// Environment override for the API base URL. Lets integration tests (and ops,
/// e.g. a proxy or Zendesk sandbox) redirect requests without touching code.
/// It only changes *where reads go* — it cannot introduce a write path.
const BASE_URL_ENV: &str = "ZENDESK_BASE_URL";

pub struct ZendeskClient {
    agent: ureq::Agent,
    base: String,
    /// `Basic base64("{email}/token:{token}")`, kept redacted so it never
    /// leaks through `Debug`/logging.
    auth_header: Redacted,
}

impl ZendeskClient {
    /// Build a client for the configured account. Base URL is
    /// `https://{subdomain}.zendesk.com`, unless `ZENDESK_BASE_URL` overrides it.
    pub fn new(cfg: &Config) -> Self {
        let base = std::env::var(BASE_URL_ENV)
            .unwrap_or_else(|_| format!("https://{}.zendesk.com", cfg.subdomain));
        Self::build(base, cfg)
    }

    /// Build a client against an explicit base URL (used by tests).
    pub fn new_with_base(base: impl Into<String>, cfg: &Config) -> Self {
        Self::build(base.into(), cfg)
    }

    fn build(base: String, cfg: &Config) -> Self {
        // Zendesk API-token basic auth: base64("{email}/token:{api_token}").
        let raw = format!("{}/token:{}", cfg.email, cfg.token.expose());
        let auth_header = Redacted::new(format!("Basic {}", STANDARD.encode(raw.as_bytes())));

        ZendeskClient {
            agent: ureq::agent(),
            base: base.trim_end_matches('/').to_string(),
            auth_header,
        }
    }

    /// Issue a GET request and return the parsed JSON body. This is the only
    /// verb the client offers. Errors are mapped to a sanitized
    /// [`ZendeskError`] at this boundary (the raw `ureq` error, which can echo
    /// the URL/host, never escapes).
    pub fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value, ZendeskError> {
        let url = format!("{}{}", self.base, path);
        let mut req = self
            .agent
            .get(&url)
            .set("Authorization", self.auth_header.expose());
        for (key, value) in query {
            req = req.query(key, value);
        }

        let response = req.call()?; // From<ureq::Error> sanitizes
        response
            .into_json::<Value>()
            .map_err(|_| ZendeskError::Decode)
    }
}
