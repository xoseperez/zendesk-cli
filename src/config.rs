//! Configuration: the single TOML file holding Zendesk connection settings.
//!
//! Secret model (constitution): **only the API token is a secret.** Subdomain
//! and email are non-secret operational identifiers that appear throughout
//! Zendesk payloads, so they are plain `String`s. The token is wrapped in
//! [`Redacted`] so it cannot leak through `Debug`/`Display` (RQ-006/RQ-007).

use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::ZendeskError;

/// A string whose `Debug`/`Display` render as `***`. Read the real value only
/// through [`Redacted::expose`], which the call sites that legitimately need it
/// (auth-header construction) use explicitly.
#[derive(Clone)]
pub struct Redacted(String);

impl Redacted {
    pub fn new(value: impl Into<String>) -> Self {
        Redacted(value.into())
    }

    /// Reveal the wrapped secret. Every use is an audit point.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Redacted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

impl fmt::Display for Redacted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

/// Resolved configuration. Derives `Debug` safely because `token`'s `Debug`
/// is `***`.
#[derive(Debug, Clone)]
pub struct Config {
    pub subdomain: String,
    pub email: String,
    pub token: Redacted,
}

/// Wire format of the TOML file. Kept private so the only public `Config` always
/// has its token wrapped.
#[derive(Deserialize)]
struct RawConfig {
    subdomain: String,
    email: String,
    token: String,
}

impl Config {
    /// Default config location: `$XDG_CONFIG_HOME/zendesk-cli/config.toml`
    /// (falling back to `~/.config/...`).
    pub fn default_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from(".config"))
            .join("zendesk-cli")
            .join("config.toml")
    }

    /// Load and validate the config. Error messages never include file
    /// contents — only the (non-secret) path — so a token in a malformed line
    /// cannot leak via the error.
    pub fn load(path: &Path) -> Result<Config, ZendeskError> {
        let text = std::fs::read_to_string(path).map_err(|e| {
            ZendeskError::Config(format!(
                "cannot read config at {}: {}",
                path.display(),
                e.kind()
            ))
        })?;

        let raw: RawConfig = toml::from_str(&text).map_err(|_| {
            ZendeskError::Config(format!(
                "invalid config at {} (expected keys: subdomain, email, token)",
                path.display()
            ))
        })?;

        if raw.subdomain.trim().is_empty()
            || raw.email.trim().is_empty()
            || raw.token.trim().is_empty()
        {
            return Err(ZendeskError::Config(
                "config keys subdomain, email and token must all be non-empty".to_string(),
            ));
        }

        Ok(Config {
            subdomain: raw.subdomain,
            email: raw.email,
            token: Redacted::new(raw.token),
        })
    }
}
