//! `tickets` subcommands: list, get, comments.
//!
//! `list` and `comments` use cursor-based pagination (CBP); `get` is a single
//! resource with no pagination.

use serde_json::{Value, json};

use crate::cli::PageArgs;
use crate::client::ZendeskClient;
use crate::error::ZendeskError;
use crate::output::Envelope;
use crate::pagination::{self, Pagination};

use super::{clamp_per_page, count_meta};

/// `GET /api/v2/tickets.json` (CBP).
pub fn list(client: &ZendeskClient, page: &PageArgs) -> Result<Envelope, ZendeskError> {
    let body = client.get("/api/v2/tickets.json", &cbp_query(page))?;
    Ok(envelope_cbp(&body, "tickets", page))
}

/// `GET /api/v2/tickets/{id}/comments.json` (CBP).
pub fn comments(
    client: &ZendeskClient,
    id: u64,
    page: &PageArgs,
) -> Result<Envelope, ZendeskError> {
    let path = format!("/api/v2/tickets/{id}/comments.json");
    let body = client.get(&path, &cbp_query(page))?;
    Ok(envelope_cbp(&body, "comments", page))
}

/// `GET /api/v2/tickets/{id}.json` (single resource, no pagination).
pub fn get(client: &ZendeskClient, id: u64) -> Result<Envelope, ZendeskError> {
    let path = format!("/api/v2/tickets/{id}.json");
    let body = client.get(&path, &[])?;
    let data = body.get("ticket").cloned().unwrap_or(Value::Null);
    Ok(Envelope {
        data,
        pagination: Pagination::default(),
        meta: json!({}),
    })
}

/// Build the CBP query (`page[size]`, `page[after]`) from the page flags.
fn cbp_query(page: &PageArgs) -> Vec<(&'static str, String)> {
    let mut query = Vec::new();
    if let Some(n) = clamp_per_page(page.per_page) {
        query.push(("page[size]", n.to_string()));
    }
    if let Some(cursor) = &page.cursor {
        query.push(("page[after]", cursor.clone()));
    }
    query
}

/// Assemble the envelope for a CBP list response, pulling `data` out of the
/// named array field.
fn envelope_cbp(body: &Value, field: &str, page: &PageArgs) -> Envelope {
    let data = body.get(field).cloned().unwrap_or(Value::Null);
    let mut pag = pagination::extract_cbp(body);
    pag.per_page = clamp_per_page(page.per_page);
    Envelope {
        data,
        pagination: pag,
        meta: count_meta(body),
    }
}
