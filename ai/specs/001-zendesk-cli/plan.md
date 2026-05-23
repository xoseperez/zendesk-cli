# Plan — zendesk-cli (read-only Zendesk CLI for an AI agent)

## Approach

The whole design hinges on one structural decision: **read-only is enforced by the type system, not by discipline.** There is exactly one way to talk to Zendesk in this codebase — a `ZendeskClient` whose only public request method is `get()`. No `post`/`put`/`delete` method is ever written, so a mutating call is *not expressible* in the source. RQ-003 then degrades from "audit every call site" to "confirm the client has no non-GET method" plus one belt-and-suspenders test that asserts every request a command issues is a GET. This is the cheapest possible way to make the constitution's GET-only rule true and keep it true.

Two other choices follow from "lean + fully static (musl)". First, use **`ureq` + `rustls`** rather than `reqwest`: `ureq` is a blocking, pure-Rust HTTP client with no `tokio`/`hyper` dependency tree, which is exactly right for a per-invocation CLI and produces a small static musl binary. (`architecture.md`/`conventions.md` have been updated from the placeholder `reqwest` mention to `ureq`.) Second, **only the API token is secret** (decision recorded post plan-review; see `constitution.md`): subdomain and email are non-secret operational data that appear throughout Zendesk payloads, so `data` is passed through unmodified — *no recursive output sanitizer*. The token is the sole protected value, and it never appears in a Zendesk read response (it lives only in the request `Authorization` header). Its only leak surface is our own formatting, closed by wrapping it in a `Redacted` newtype (no leaking `Debug`/`Display`) and by mapping `ureq`'s raw error (which can echo back request material) to a sanitized `ZendeskError` at the client boundary.

The output envelope `{data, pagination, meta}` absorbs Zendesk's two pagination models behind one opaque `pagination.next` token. Crucially, that token is built from **`meta.after_cursor`/`before_cursor` (CBP) or the parsed page number (offset)** — never from `links.next`/`next_page` full URLs — so the agent advances pages identically and the token stays a tidy opaque value rather than a sprawling URL.

## Target shape

```
zendesk-cli/
├─ Cargo.toml                  # deps: clap(derive), ureq(default-features=false, rustls+json), base64, serde, serde_json, toml, dirs, thiserror
├─ .cargo/config.toml          # default target hint / linker for musl (optional)
├─ src/
│  ├─ main.rs                  # clap parse → dispatch → top-level error mapping to sanitized stderr + exit code
│  ├─ cli.rs                   # clap structs: Cli{ config, format, command }, Commands, Pagination flags
│  ├─ config.rs                # Config{ subdomain, email, token: Redacted }, default_path(), load()
│  ├─ error.rs                 # ZendeskError (thiserror), From<ureq::Error> that strips URL/host
│  ├─ client.rs                # ZendeskClient::get() — the ONLY request path; builds auth header + base URL
│  ├─ pagination.rs            # Pagination{ next, prev, per_page }; extract_cbp(), extract_offset()
│  ├─ output.rs                # Envelope{ data, pagination, meta }; render_json(), render_table()
│  └─ commands/
│     ├─ mod.rs
│     ├─ tickets.rs            # list(), get(id), comments(id)
│     └─ search.rs             # search(query)
└─ tests/
   ├─ readonly.rs              # RQ-003: every request method == GET (httpmock)
   ├─ auth.rs                  # RQ-001: Authorization == Basic base64("{email}/token:{token}")
   ├─ commands.rs              # RQ-002/RQ-005: each subcommand, envelope shape, table rendering
   └─ redaction.rs             # RQ-006/RQ-007: subdomain/email/token absent from stdout+stderr, incl. induced errors
```

Key signatures / contracts:

```rust
// config.rs
pub struct Redacted(String);                       // Debug/Display => "***"; .expose() to read
// subdomain/email are non-secret (plain String); only token is Redacted.
// Config can derive Debug safely because token's Debug is "***".
pub struct Config { pub subdomain: String, pub email: String, pub token: Redacted }
impl Config {
    pub fn default_path() -> PathBuf;              // $XDG_CONFIG_HOME/zendesk-cli/config.toml via `dirs`
    pub fn load(path: &Path) -> Result<Config, ZendeskError>;
}

// client.rs — the read-only choke point
pub struct ZendeskClient { agent: ureq::Agent, base: String, auth_header: Redacted }
impl ZendeskClient {
    pub fn new(cfg: &Config) -> Self;              // base = https://{subdomain}.zendesk.com
    // auth_header = Redacted("Basic " + base64("{email}/token:{token}"))  -- base64 crate
    pub fn get(&self, path: &str, query: &[(&str, String)])
        -> Result<serde_json::Value, ZendeskError>;   // ONLY verb. No post/put/delete exist.
}

// pagination.rs — tokens are opaque cursors/page-numbers, NEVER full URLs
pub struct Pagination { pub next: Option<String>, pub prev: Option<String>, pub per_page: Option<u32> }
pub fn extract_cbp(body: &Value) -> Pagination;    // meta.after_cursor/before_cursor, gated by meta.has_more
pub fn extract_offset(body: &Value) -> Pagination; // parse `page=` out of next_page/previous_page → page number

// output.rs
pub struct Envelope { pub data: Value, pub pagination: Pagination, pub meta: Value }
pub fn render(env: &Envelope, fmt: OutputFormat) -> String;   // json (default) | table
```

Auth header: `Basic base64("{email}/token:{token}")` (Zendesk API-token basic auth). Built once in `ZendeskClient::new`, stored as `Redacted`.

CLI surface (clap):

```
zendesk [--config <path>] [--format json|table] <command>
  tickets list      [--per-page <N>] [--cursor <TOKEN>]
  tickets get       <id>
  tickets comments  <id> [--per-page <N>] [--cursor <TOKEN>]
  search            <query> [--per-page <N>] [--cursor <TOKEN>]
```

`--cursor <TOKEN>` is the opaque value the agent copies from a prior response's `pagination.next`. The client interprets it per endpoint: CBP endpoints apply it as `page[after]`; search applies it as `page` (offset). `--per-page` maps to `page[size]` (CBP) or `per_page` (search), clamped to 100.

## Phases

1. **Phase 1 — Skeleton, config, CLI parsing**
   - Check for existing Cargo files first, then `cargo init --bin`; populate `Cargo.toml` — pin `ureq` with `default-features = false` and only the `rustls`+`json` features (no `native-tls`), add `base64`, `clap`(derive), `serde`/`serde_json`, `toml`, `dirs`, `thiserror`; add `.cargo/config.toml` musl note.
   - `config.rs`: `Redacted` newtype (custom `Debug`/`Display` → `***`, `.expose()`), `Config`, `default_path()` (XDG via `dirs`), `load()` parsing TOML and validating required fields.
   - `cli.rs`: clap derive structs for `Cli`, `Commands`, `OutputFormat`, pagination flags.
   - `main.rs`: parse args, load config, dispatch to a stub returning `unimplemented` per command; map any `ZendeskError` to a sanitized stderr line + nonzero exit code.

2. **Phase 2 — Error sanitization + GET-only client**
   - `error.rs`: `ZendeskError` enum (`Config`, `Http{status}`, `Network`, `Decode`, `Auth`); `From<ureq::Error>` that records status code but **drops the URL/host** so the subdomain never reaches `Display`.
   - `client.rs`: `ZendeskClient::new` (base URL from subdomain; auth header `Basic " + base64("{email}/token:{token}")` via the `base64` crate, stored as `Redacted`); single `get(path, query)` issuing `agent.get(url).set("Authorization", …).call()`, mapping errors via `error.rs`, returning parsed `serde_json::Value`.

3. **Phase 3 — Pagination + output envelope**
   - `pagination.rs`: `extract_cbp()` (read `meta.after_cursor`/`before_cursor`, gate on `meta.has_more`; **do not** read `links.next` URLs) and `extract_offset()` (parse `page=` out of `next_page`/`previous_page`, expose only the page number).
   - `output.rs`: `Envelope` serialization to the `{data, pagination, meta}` JSON shape; `render_table()` for the per-command columns (see Open questions for column choices).

4. **Phase 4 — Commands**
   - `commands/tickets.rs`: `list` → `GET /api/v2/tickets.json` (CBP); `get` → `GET /api/v2/tickets/{id}.json` (no pagination); `comments` → `GET /api/v2/tickets/{id}/comments.json` (CBP). Each builds `data` + `Pagination` + `meta`.
   - `commands/search.rs`: `search` → `GET /api/v2/search.json?query=…` (offset; `count`→meta, `next_page`→pagination). Note the 1000-result ceiling in `meta`.
   - Wire dispatch in `main.rs` to real commands; pick `render()` by `--format`.

5. **Phase 5 — Tests + static-build evidence**
   - Dev-dep `httpmock` (blocking, fits `ureq`). Tests: `readonly.rs` (assert every issued request is GET), `auth.rs` (Authorization header value), `commands.rs` (each subcommand against mocked bodies; envelope shape; `pagination.next` contains no URL; table), `redaction.rs` (a **successful** command whose mocked body includes subdomain-bearing `url` fields, **plus** an induced HTTP 500 and a connection error; assert the **API token** and encoded auth header are absent from captured stdout+stderr — subdomain/email may legitimately appear in `data`).
   - Build `--target x86_64-unknown-linux-musl --release`; capture `file` + `ldd` output **and `cargo tree` (asserting no `openssl`/`native-tls`)** as RQ-004 evidence.

## Sequencing

Phases are mostly linear because Phase 4 commands depend on the client (P2), pagination, and output (P3). Phase 1 stands alone and leaves the tree compiling (commands stubbed). Phase 2 and the non-rendering half of Phase 3 (`pagination.rs`) are independent and could be done in parallel. The tree is buildable at every phase boundary; it is only *useful* after Phase 4. The read-only test (`readonly.rs`) can be scaffolded as soon as Phase 2 lands, before commands exist, to lock the invariant early. Phase 5's musl build evidence (RQ-004) can be collected any time after Phase 1 but is most meaningful once the full dependency set is present.

## Requirement coverage plan

| Requirement ID | Planned implementation touchpoints | Verification approach | Planned evidence artifact |
|---|---|---|---|
| RQ-001 | `client.rs` auth header `Basic base64("{email}/token:{token}")`; `config.rs` load | Integration test (httpmock) asserting the `Authorization` header on a request; manual run vs real subdomain | `tests/auth.rs`; run transcript (token redacted) |
| RQ-002 | `commands/tickets.rs` (list/get/comments), `commands/search.rs`; dispatch in `main.rs` | Test per subcommand against mocked responses; manual run | `tests/commands.rs`; run transcript |
| RQ-003 | `client.rs` exposes only `get()`; no non-GET method exists anywhere | Inspection (type has no write method) **+** `tests/readonly.rs` asserting every issued request method == GET | This plan's "Target shape" note + `tests/readonly.rs` |
| RQ-004 | `Cargo.toml` (`ureq` `default-features=false` + rustls/json, `base64`, no openssl); musl target build | `cargo build --release --target x86_64-unknown-linux-musl`; `file` ⇒ "statically linked", `ldd` ⇒ "not a dynamic executable"; `cargo tree` shows no `openssl`/`native-tls` | Build log + `file`/`ldd`/`cargo tree` output committed under the spec folder |
| RQ-005 | `output.rs` `Envelope{data,pagination,meta}` (raw `data`, no sanitizer) + `render_json`/`render_table`; `pagination.rs` (opaque tokens) | Test asserting envelope shape (data preserved unmodified, pagination/meta present, `pagination.next` has no URL) for JSON and column output for table | `tests/commands.rs` snapshots |
| RQ-006 | `config.rs` `Redacted` token (no leaking `Debug`/`Display`); `error.rs` `From<ureq::Error>` sanitizes (drops echoed request material); sanitized stderr in `main.rs` | Inspection + `tests/redaction.rs` across a successful command (body with subdomain `url`s), HTTP 500, and connection error, asserting the **token** + encoded auth header are absent from stdout+stderr | `tests/redaction.rs`; manual error review |
| RQ-007 | No `config`/`show-config` subcommand in `cli.rs`; `Redacted` blocks accidental echo | Inspection (no secret-dumping command) + test asserting token never appears in any command's output | Code-review note + assertion in `tests/redaction.rs` |

## Verification

- **Commands:** `cargo test` (httpmock-backed integration tests cover RQ-001/002/003/005/006/007).
- **Lint/format:** `cargo fmt --check`, `cargo clippy -- -D warnings`.
- **Static binary (RQ-004):** `cargo build --release --target x86_64-unknown-linux-musl`, then `file target/.../zendesk` (expect "statically linked"), `ldd target/.../zendesk` (expect "not a dynamic executable"), and `cargo tree -e normal | grep -iE 'openssl|native-tls'` (expect empty). Save all three outputs as `ai/specs/001-zendesk-cli/evidence-rq004.txt`.
- **Read-only (RQ-003):** the `readonly.rs` test fails the build if any request method other than GET is observed; this is the operational gate, backed by the structural guarantee that no write method exists.
- **Redaction (RQ-006/007):** `redaction.rs` captures process output across a successful command and induced error paths and asserts the **API token** (and encoded auth header) never appears; subdomain/email are non-secret and may appear in `data`.
- **"Done" means:** all four subcommands return the `{data, pagination, meta}` envelope (and a table under `--format table`) against mocked Zendesk responses; `cargo test`, `fmt`, and `clippy` are clean; a musl static binary builds with `file`/`ldd` confirming no dynamic linkage; and a manual run against a real Zendesk subdomain returns real data with no credential appearing in any output.

## Open questions

*(Resolved post plan-review: only the API token is secret — no recursive output sanitizer, raw `data` passes through; pagination tokens are opaque cursors/page-numbers, never URLs; `base64` crate added for the auth header; `ureq` features pinned + `cargo tree` openssl-absence check; target is `x86_64-unknown-linux-musl`; `architecture.md`/`conventions.md` updated to `ureq`.)*

- **Table columns** (`render_table`): proposed defaults — tickets list/get: `id, subject, status, requester_id, updated_at`; comments: `id, author_id, created_at, public, body(truncated)`; search: results are heterogeneous (tickets/users/orgs), so table mode is best-effort (`id, type, …`) with JSON recommended for search. Confirm columns during implementation.
- **Unified `--cursor`:** one opaque `--cursor` flag across all commands (kept, per review) — the value is a CLI continuation token, not Zendesk's original URL, and its internal meaning differs (CBP cursor vs page number). Documented as such.
- **musl prerequisites:** building `rustls`/`ring` for `x86_64-unknown-linux-musl` may require `musl-tools`/`musl-gcc` on the build host; ensure the toolchain target is installed (`rustup target add x86_64-unknown-linux-musl`).
- **`/search/export` (cursor, no 1000 cap):** intentionally out of scope for v1; standard `search.json` with the 1000-result ceiling is accepted. Flag if deep search export is needed sooner.
