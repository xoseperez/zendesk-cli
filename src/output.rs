//! Output envelope and rendering.
//!
//! Every command returns the same `{data, pagination, meta}` envelope (RQ-005).
//! `data` is the raw Zendesk object/array passed through unmodified — there is
//! no sanitizer, because subdomain/email in payloads are non-secret operational
//! data and the token never appears in a read response.

use serde::Serialize;
use serde_json::Value;

use crate::cli::OutputFormat;
use crate::pagination::Pagination;

#[derive(Debug, Serialize)]
pub struct Envelope {
    pub data: Value,
    pub pagination: Pagination,
    pub meta: Value,
}

/// Render the envelope in the requested format.
pub fn render(env: &Envelope, fmt: OutputFormat) -> String {
    match fmt {
        OutputFormat::Json => {
            serde_json::to_string_pretty(env).unwrap_or_else(|_| "{}".to_string())
        }
        OutputFormat::Table => render_table(env),
    }
}

/// Preferred column order across the heterogeneous resources we render. Columns
/// not present in the data are skipped; this keeps table mode best-effort
/// (JSON remains the recommended machine path, especially for search).
const PREFERRED_COLUMNS: &[&str] = &[
    "id",
    "type",
    "subject",
    "status",
    "requester_id",
    "author_id",
    "public",
    "created_at",
    "updated_at",
    "body",
];

const MAX_CELL: usize = 50;

fn render_table(env: &Envelope) -> String {
    let rows: Vec<&Value> = match &env.data {
        Value::Array(items) => items.iter().collect(),
        Value::Null => Vec::new(),
        other => vec![other],
    };

    if rows.is_empty() {
        return "(no results)".to_string();
    }

    // Columns = preferred keys present in any row; fall back to the first row's
    // keys if none of the preferred columns appear.
    let mut columns: Vec<String> = PREFERRED_COLUMNS
        .iter()
        .filter(|key| rows.iter().any(|row| row.get(**key).is_some()))
        .map(|s| s.to_string())
        .collect();
    if columns.is_empty()
        && let Some(obj) = rows[0].as_object()
    {
        columns = obj.keys().cloned().collect();
    }
    if columns.is_empty() {
        return "(no tabular fields)".to_string();
    }

    // Pre-render cells and compute column widths.
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|row| columns.iter().map(|col| cell(row.get(col))).collect())
        .collect();

    let widths: Vec<usize> = columns
        .iter()
        .enumerate()
        .map(|(i, col)| {
            cells
                .iter()
                .map(|r| r[i].len())
                .max()
                .unwrap_or(0)
                .max(col.len())
        })
        .collect();

    let mut out = String::new();
    push_row(&mut out, &columns, &widths);
    let sep: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
    push_row(&mut out, &sep, &widths);
    for row in &cells {
        push_row(&mut out, row, &widths);
    }

    if let Some(next) = &env.pagination.next {
        out.push_str(&format!("\n(next cursor: {next})"));
    }
    out
}

fn push_row(out: &mut String, values: &[String], widths: &[usize]) {
    let line: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(i, v)| format!("{:width$}", v, width = widths[i]))
        .collect();
    out.push_str(line.join("  ").trim_end());
    out.push('\n');
}

/// Render a single JSON value as a compact, single-line, length-capped cell.
fn cell(value: Option<&Value>) -> String {
    let raw = match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    };
    let flat = raw.replace(['\n', '\r'], " ");
    if flat.chars().count() > MAX_CELL {
        let truncated: String = flat.chars().take(MAX_CELL - 1).collect();
        format!("{truncated}…")
    } else {
        flat
    }
}
