# Architecture

A stable, project-wide map of how this system is put together. Update only when topology changes.

## What this repo ships

A single Rust binary, `zendesk-cli` (the library crate is `zendesk`), that an AI agent (or a human) invokes per-command to **read** from a Zendesk account via the [Zendesk API](https://developer.zendesk.com/api-reference/). It is read-only by design and configured by one TOML file. Not a service — it runs, does one query, prints output, and exits.

## Process / module layout

```
zendesk-cli <resource> <action> [flags]  # e.g. `zendesk-cli tickets list`, `zendesk-cli search "..."`

main / CLI parsing (clap)
  └─ command dispatch
       ├─ config loader      → reads ~/.config/zendesk-cli/config.toml (--config override)
       │                        provides subdomain + email + API token
       ├─ zendesk client     → GET-only HTTP wrapper (ureq + rustls), builds auth header,
       │                        handles pagination (single page + --page/--per-page)
       │     ├─ tickets       → list / get <id> / comments <id>
       │     └─ search        → unified search query
       └─ output formatter    → JSON (default) | table (--format table)
```

The client layer is the read-only choke point: it exposes only GET, so write operations are not expressible (constitution + RQ-003).

## Persistence

- **No application state is persisted.** The only stored file is the user-provided config (`~/.config/zendesk-cli/config.toml`) holding the Zendesk subdomain, email, and API token. The tool reads it; it does not write it.

## External integrations

- **Zendesk REST API** (`https://<subdomain>.zendesk.com/api/v2/...`), authenticated with API token + email basic auth. All calls are GET. Reached exclusively through the client wrapper described above.

## See also

- `conventions.md` — coding standards
- `constitution.md` — non-negotiables
- `specs/001-zendesk-cli/spec.md` — the founding feature spec
