# Tasks — zendesk-cli (read-only Zendesk CLI for an AI agent)

Derived from `plan.md`. Check items off as you complete them. Add new items as the work surfaces them — the plan is a forecast; reality wins.

## Phase 1 — Skeleton, config, CLI parsing
- [x] Check for existing Cargo files, then `cargo init --bin`; populate `Cargo.toml` (clap derive; `ureq` with `default-features=false` + rustls/json only; `base64`; serde, serde_json, toml, dirs, thiserror); add `.cargo/config.toml` musl note
- [x] `config.rs`: `Redacted` token newtype (Debug/Display → `***`, `.expose()`); `Config{subdomain,email,token}` (subdomain/email plain — non-secret; token Redacted); `default_path()` (XDG via `dirs`), `load()` with required-field validation
- [x] `cli.rs`: clap structs `Cli{config,format,command}`, `Commands`, `OutputFormat`, pagination flags
- [x] `main.rs`: parse → load config → dispatch (real commands via `lib.rs::run`); map `ZendeskError` to sanitized stderr + nonzero exit

## Phase 2 — Error sanitization + GET-only client
- [x] `error.rs`: `ZendeskError` enum + `From<ureq::Error>` that keeps status but drops echoed request material (sanitized; token never surfaced)
- [x] `client.rs`: `ZendeskClient::new` (base URL; auth header `Basic base64("{email}/token:{token}")` via `base64`, stored `Redacted`) and single `get(path, query)` — no non-GET method exists

## Phase 3 — Pagination + output envelope
- [x] `pagination.rs`: `extract_cbp()` (meta.after_cursor/before_cursor, has_more gate — NOT links.next URLs) and `extract_offset()` (parse `page=` from next_page/previous_page → page number only)
- [x] `output.rs`: `Envelope{data,pagination,meta}` JSON serialization + `render_table()`

## Phase 4 — Commands
- [x] `commands/tickets.rs`: `list` (CBP), `get` (single), `comments` (CBP)
- [x] `commands/search.rs`: `search` (offset; count→meta, next_page→pagination; note 1000 cap)
- [x] Wire real dispatch + `render()` format selection in `main.rs` (in `lib.rs::run`/`dispatch`)

## Phase 5 — Tests + static-build evidence
- [x] `tests/readonly.rs` (RQ-003): assert every issued request method == GET (httpmock)
- [x] `tests/auth.rs` (RQ-001): assert `Authorization: Basic base64("{email}/token:{token}")`
- [x] `tests/commands.rs` (RQ-002/005): each subcommand, envelope shape, `pagination.next` has no URL, table rendering
- [x] `tests/redaction.rs` (RQ-006/007): successful command with subdomain-bearing `url` fields **+** induced HTTP 500 + connection error; assert API token + encoded auth header absent from stdout+stderr (subdomain/email may appear in `data`)
- [x] Build `--target x86_64-unknown-linux-musl --release`; captured `file`/`ldd`/`cargo tree`(no openssl/native-tls) → `ai/specs/001-zendesk-cli/evidence-rq004.txt` (`musl-gcc`/`musl-libc-static` now installed; 2.1 MB static binary)

## Verification
- [x] `cargo test` green (14 tests: 3 unit + 11 integration)
- [x] `cargo fmt --check` clean
- [x] `cargo clippy -- -D warnings` clean
- [x] musl static build confirmed by `file` ("static-pie linked" — fully static, no interpreter) + `ldd` ("statically linked") + `cargo tree` (no openssl/native-tls)
- [ ] Manual run against a real Zendesk subdomain returns data with no credential in any output — **pending** (requires real credentials; not part of the automated suite)

## Notes
- Pagination is mixed: CBP for tickets list / comments; offset (page/per_page, 1000-result cap) for search. The envelope's `pagination.next` hides this behind one opaque token (cursor or page number — never a URL).
- Secret model: **only the API token** is confidential (subdomain/email are non-secret operational data; raw Zendesk `data` passes through unmodified). Decision recorded in `constitution.md` after the 001 plan review.
- Remaining presentation decisions (from `plan.md`): table columns per command (confirm during impl); unified `--cursor` kept; `/search/export` out of v1.
- Build prereq: `rustup target add x86_64-unknown-linux-musl` (+ possibly `musl-tools`).
