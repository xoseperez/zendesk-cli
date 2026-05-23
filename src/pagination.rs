//! Pagination extraction.
//!
//! Zendesk uses two pagination models; this module collapses both into one
//! [`Pagination`] whose `next`/`prev` are **opaque tokens, never full URLs**:
//!
//! * Cursor-based pagination (CBP) — tickets list, ticket comments — exposes
//!   `meta.after_cursor`/`before_cursor`, gated by `meta.has_more`.
//! * Offset pagination — search — exposes `next_page`/`previous_page` *URLs*;
//!   we parse only the `page=` number out of them, never the URL itself.

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize, PartialEq, Eq, Default)]
pub struct Pagination {
    pub next: Option<String>,
    pub prev: Option<String>,
    pub per_page: Option<u32>,
}

/// Cursor-based pagination: read `meta.after_cursor`/`before_cursor`. `next` is
/// only offered when `meta.has_more` is true. We deliberately ignore
/// `links.next`/`links.prev` (which are full URLs).
pub fn extract_cbp(body: &Value) -> Pagination {
    let meta = body.get("meta");
    let has_more = meta
        .and_then(|m| m.get("has_more"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let next = if has_more {
        meta.and_then(|m| m.get("after_cursor"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    } else {
        None
    };

    let prev = meta
        .and_then(|m| m.get("before_cursor"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    Pagination {
        next,
        prev,
        per_page: None,
    }
}

/// Offset pagination: parse the `page=` number out of `next_page`/`previous_page`
/// so the token stays a tidy opaque page number rather than a full URL.
pub fn extract_offset(body: &Value) -> Pagination {
    let next = body
        .get("next_page")
        .and_then(Value::as_str)
        .and_then(page_param);
    let prev = body
        .get("previous_page")
        .and_then(Value::as_str)
        .and_then(page_param);

    Pagination {
        next,
        prev,
        per_page: None,
    }
}

/// Extract the value of the `page` query parameter from a URL, returning just
/// the page number (e.g. `"3"`). Returns `None` if absent. Never returns the URL.
fn page_param(url: &str) -> Option<String> {
    let query = url.split('?').nth(1)?;
    query.split('&').find_map(|pair| {
        pair.strip_prefix("page=")
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cbp_offers_next_only_when_has_more() {
        let body =
            json!({ "meta": { "has_more": true, "after_cursor": "abc", "before_cursor": "xyz" } });
        let p = extract_cbp(&body);
        assert_eq!(p.next.as_deref(), Some("abc"));
        assert_eq!(p.prev.as_deref(), Some("xyz"));

        let body = json!({ "meta": { "has_more": false, "after_cursor": "abc" } });
        assert_eq!(extract_cbp(&body).next, None);
    }

    #[test]
    fn offset_extracts_page_number_not_url() {
        let body = json!({
            "next_page": "https://acme.zendesk.com/api/v2/search.json?query=x&page=4",
            "previous_page": "https://acme.zendesk.com/api/v2/search.json?query=x&page=2"
        });
        let p = extract_offset(&body);
        assert_eq!(p.next.as_deref(), Some("4"));
        assert_eq!(p.prev.as_deref(), Some("2"));
        // The token must never be a URL.
        assert!(!p.next.unwrap().contains("http"));
    }

    #[test]
    fn offset_null_pages() {
        let body = json!({ "next_page": null, "previous_page": null });
        assert_eq!(extract_offset(&body), Pagination::default());
    }
}
