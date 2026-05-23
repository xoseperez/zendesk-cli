# Spec — 001-zendesk-cli

## Problem
There is no convenient, scriptable way for an **AI agent** to read from a Zendesk account. Driving the Zendesk web UI is not viable for an agent, and hand-rolling raw [Zendesk API](https://developer.zendesk.com/api-reference/) calls (auth, pagination, error handling) on every invocation is repetitive and error-prone. A small, predictable command-line surface lets an agent query Zendesk reliably.

## Goal
A lean CLI tool — a single binary plus a configuration file — that an AI agent invokes to **read** from a Zendesk account via the Zendesk API. Success means an agent can authenticate, search, list, and fetch Zendesk resources from the terminal with stable, machine-friendly output, and **cannot** mutate anything in the account.

## Non-goals
- **No write operations of any kind** in this version: no creating/updating/deleting tickets, no status changes, no sending messages/comments, no macros, no side-effecting actions. Read-only only. (May be revisited in a future spec.)
- Not a general-purpose Zendesk admin tool or a human-facing TUI.
- Not a long-running service/daemon — it is invoked per-command.
- **Agent isolation (sandboxing the consuming agent (`hermes`) off the config path + Zendesk egress) is NOT built into this binary** — it is a deployment/operational posture (see `ai/constitution.md` → Threat model). The binary's job is to be read-only and to never leak the token.
- No separate-UID credential broker / setgid mechanism in v1 (threat model is trusted-but-fallible).

## User-facing behavior
Command shape: `zendesk <resource> <action> [flags]`. v1 surface:
- `zendesk tickets list` — list tickets (paginated).
- `zendesk tickets get <id>` — fetch a single ticket.
- `zendesk tickets comments <id>` — read a ticket's comments.
- `zendesk search "<query>"` — Zendesk unified search.

Output defaults to **JSON** (for AI-agent consumption); `--format table` produces a human-readable table.

**JSON output contract:** every response is a stable envelope, regardless of endpoint:

```json
{
  "data":       /* raw Zendesk object or array, fields preserved */,
  "pagination": { "next": "<cursor or null>", "prev": "<cursor or null>", "per_page": 100 },
  "meta":       { "count": 42 }
}
```

This gives the agent a consistent shape and a uniform place to find pagination state while preserving original Zendesk fields (including `url` fields and requester/author emails) under `data` — the subdomain and emails in payloads are **non-secret operational data** (see Constraints / `ai/constitution.md`), so `data` is passed through unmodified.

**Pagination:** v1 is **cursor-first** — it uses Zendesk's recommended cursor-based pagination where the endpoint supports it (tickets list, ticket comments), and offset for `search` (which only supports offset, with a 1000-result / 10-page cap). `pagination.next`/`prev` are **opaque tokens, never full URLs** — derived from `meta.after_cursor`/`before_cursor` for CBP and from the parsed page number for offset. Default is one page; the agent advances by passing the returned token back via `--cursor`. (Per-endpoint mapping detailed in `plan.md`.)

A `--config <path>` flag overrides the default config location; a `--profile` concept is out of scope (single account).

## Constraints
- **Read-only enforcement is a hard requirement.** The binary must not be capable of issuing mutating Zendesk API calls (only GET-style / search / list / show endpoints). This is a non-negotiable for this version — cross-link `ai/constitution.md` (Scope).
- **Lean footprint:** a single self-contained binary + one config file. "Self-contained" means a **fully static binary** (musl target + pure-Rust TLS via `rustls`, no system OpenSSL), runnable on any Linux host with no interpreter/runtime/library deps. Minimal external crates.
- **Credential handling:** Zendesk connection settings (subdomain, email, API token) live in a single config file at `~/.config/zendesk-cli/config.toml` (XDG; `--config <path>` overrides). Single account — no multi-profile in v1. **Only the API token is treated as a secret** that must never appear in output; the subdomain and email are non-secret operational identifiers (they appear throughout Zendesk payloads as legitimate data). The token never appears in any Zendesk read response — it lives only in the request `Authorization` header — so the only leak surface is our own `Debug`/error formatting, which is guarded. (Decision recorded post plan-review; see `ai/constitution.md`.)
- **Language:** **Rust** (decided). Small static binary; type system used to model read-only structurally.
- **Auth:** Zendesk **API token + email** (basic auth `email/token:API_TOKEN`), credentials read from the config file.

## Requirements contract
List the feature requirements as stable IDs and define how each one will be proven.

| Requirement ID | Requirement statement | Verification method | Evidence artifact |
|---|---|---|---|
| RQ-001 | The CLI authenticates to the Zendesk API using API token + email read from the config file. | Test (integration against a mock/recorded Zendesk endpoint asserting the `Authorization` header) + manual run against a real subdomain. | Integration test + run log/screenshot. |
| RQ-002 | The CLI supports read operations only for in-scope resources: `tickets list`, `tickets get <id>`, `tickets comments <id>`, `search "<query>"`. | Test per subcommand (mocked responses) + manual run. | Per-command tests + run transcript. |
| RQ-003 | The CLI is incapable of performing any mutating Zendesk API call (no POST/PUT/DELETE / status change / message send). | Inspection (the HTTP client only exposes GET; no write paths in code) + test asserting no non-GET request is ever issued. | Code-structure note in `plan.md` + a test that fails if a non-GET method is used. |
| RQ-004 | The tool ships as a single fully static binary (musl + rustls) plus one config file, with no runtime/library dependencies. | Build + inspection: `cargo build --release --target x86_64-unknown-linux-musl` yields one binary; `file` reports "statically linked" and `ldd` reports "not a dynamic executable". | Build log + `file`/`ldd` output. |
| RQ-005 | Output defaults to a stable JSON envelope `{data, pagination, meta}` with raw Zendesk fields preserved under `data`; `--format table` gives a human-readable table. `pagination` tokens are opaque (never full URLs). | Test asserting envelope shape (data preserved unmodified, pagination/meta present, `pagination.next` contains no URL) for JSON and column output for `--format table`. | Snapshot/test output. |
| RQ-006 | The **API token** is never written to logs, stdout, stderr, **or error messages** — including errors surfaced from the HTTP, config, and auth paths. (Subdomain/email are non-secret and may appear in `data`.) | Inspection (token wrapped in a `Redacted` newtype with no leaking `Debug`/`Display`; HTTP-client errors are sanitized, never surfaced raw) + tests asserting the token (and encoded auth header) is absent from stdout+stderr across a **successful** command, an HTTP error, and a connection error. | Redaction tests (success + error cases) + manual review. |
| RQ-007 | No subcommand or flag echoes the resolved config/credentials (no secret-dumping surface). | Inspection (no config-dump command exists) + test asserting the token never appears in any command's output. | Code review note + test. |

Rules:
- Every requirement must have a unique ID (`RQ-001`, `RQ-002`, ...).
- IDs are stable: once created, do not renumber.
- Verification method must be concrete and project-realistic; tests are optional.
- Evidence artifact must be inspectable by a reviewer (file path, log, report, or explicit manual procedure).

## Open questions
*(Resolved: config is TOML (constitution); JSON output is the `{data, pagination, meta}` envelope with raw `data`; "self-contained" = fully static `x86_64-unknown-linux-musl` + rustls; pagination verified per-endpoint — CBP for tickets list / comments, offset for search; only the API token is secret — subdomain/email are non-secret operational data; pagination tokens are opaque, never URLs.)*

- Env-var override of secrets was not requested for v1; revisit if agent/CI usage needs it.
- Table column selection per command is a presentation detail to confirm during implementation (see `plan.md`); JSON remains the recommended machine path, especially for heterogeneous `search` results.
