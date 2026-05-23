//! Command implementations. Each builds the `{data, pagination, meta}`
//! envelope from a single GET via the read-only client.

pub mod search;
pub mod tickets;

use serde_json::{Value, json};

/// Clamp a requested page size to Zendesk's maximum of 100.
fn clamp_per_page(per_page: Option<u32>) -> Option<u32> {
    per_page.map(|n| n.min(100))
}

/// Build a `meta` object carrying the result count if the response has one.
fn count_meta(body: &Value) -> Value {
    json!({ "count": body.get("count").cloned().unwrap_or(Value::Null) })
}
