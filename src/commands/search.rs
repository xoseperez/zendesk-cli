//! `search` subcommand: `GET /api/v2/search.json?query=…`.
//!
//! Search supports only offset pagination, with a hard 1000-result / 10-page
//! ceiling — surfaced in `meta.result_ceiling`. Results are heterogeneous
//! (tickets/users/orgs), so JSON is the recommended output.

use serde_json::json;

use crate::cli::PageArgs;
use crate::client::ZendeskClient;
use crate::error::ZendeskError;
use crate::output::Envelope;
use crate::pagination;

use super::clamp_per_page;

/// Zendesk's standard search caps results at 1000 (10 pages of 100).
const SEARCH_RESULT_CEILING: u32 = 1000;

pub fn search(
    client: &ZendeskClient,
    query: &str,
    page: &PageArgs,
) -> Result<Envelope, ZendeskError> {
    let mut params: Vec<(&str, String)> = vec![("query", query.to_string())];
    let per_page = clamp_per_page(page.per_page);
    if let Some(n) = per_page {
        params.push(("per_page", n.to_string()));
    }
    if let Some(cursor) = &page.cursor {
        // For search the opaque token is a page number (offset pagination).
        params.push(("page", cursor.clone()));
    }

    let body = client.get("/api/v2/search.json", &params)?;
    let data = body
        .get("results")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let mut pag = pagination::extract_offset(&body);
    pag.per_page = per_page;

    let meta = json!({
        "count": body.get("count").cloned().unwrap_or(serde_json::Value::Null),
        "result_ceiling": SEARCH_RESULT_CEILING,
    });

    Ok(Envelope {
        data,
        pagination: pag,
        meta,
    })
}
