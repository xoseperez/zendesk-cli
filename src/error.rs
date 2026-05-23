//! Error type for the CLI.
//!
//! Every error that can reach a user (stderr) lives here. The `Display`
//! messages are deliberately terse and **carry no request material** — no URL,
//! host, header, or body — so the API token (and the rest of the request) can
//! never leak through an error path (RQ-006).

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ZendeskError {
    /// Problem reading or parsing the config file. The message may name the
    /// config *path* (non-secret) but never echoes file contents, so a token
    /// sitting in a malformed line cannot leak.
    #[error("config error: {0}")]
    Config(String),

    /// Authentication was rejected by Zendesk (HTTP 401/403).
    #[error("authentication failed (check email + API token)")]
    Auth,

    /// Zendesk returned a non-success HTTP status. Only the numeric status is
    /// surfaced; the response body (which can echo request material) is dropped.
    #[error("zendesk returned HTTP {status}")]
    Http { status: u16 },

    /// Transport-level failure (DNS, connect, TLS, timeout). The underlying
    /// `ureq` transport error — which can contain the full URL/host — is
    /// intentionally discarded.
    #[error("network error contacting Zendesk")]
    Network,

    /// The response body was not the JSON we expected.
    #[error("failed to decode Zendesk response")]
    Decode,
}

impl From<ureq::Error> for ZendeskError {
    /// Map `ureq`'s error into a sanitized variant. `ureq::Error` (and the
    /// `Response`/transport it carries) can echo the request URL and headers,
    /// so we extract only the numeric status and drop everything else.
    fn from(err: ureq::Error) -> Self {
        match err {
            ureq::Error::Status(401 | 403, _) => ZendeskError::Auth,
            ureq::Error::Status(status, _) => ZendeskError::Http { status },
            ureq::Error::Transport(_) => ZendeskError::Network,
        }
    }
}
