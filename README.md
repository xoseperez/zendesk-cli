# zendesk-cli

A lean, **read-only** [Zendesk](https://developer.zendesk.com/api-reference/) command-line tool, built for AI agents (and humans) to query a Zendesk account from the terminal with stable, machine-friendly output.

It is read-only **by design**: the HTTP client exposes only `GET`, so a mutating call (create/update/delete, status change, comment send, …) is not even expressible in the source. Output defaults to a predictable JSON envelope so an agent always knows where to find data and pagination state.

- **Single static binary** + one TOML config file — no runtime/interpreter/library dependencies.
- **API-token auth** for a single Zendesk account.
- **Only the API token is secret**: it is wrapped in a redacted type and never appears in stdout, stderr, or error messages. Subdomain and email are non-secret operational data and pass through unmodified in responses.

## Commands

```
zendesk-cli [--config <path>] [--format json|table] <command>

  tickets list      [--per-page <N>] [--cursor <TOKEN>]   # list tickets (one page)
  tickets get       <id>                                  # fetch a single ticket
  tickets comments  <id> [--per-page <N>] [--cursor <TOKEN>]  # read a ticket's comments
  search            "<query>" [--per-page <N>] [--cursor <TOKEN>]  # unified Zendesk search
```

Global flags:

| Flag | Default | Meaning |
|---|---|---|
| `--config <path>` | `$XDG_CONFIG_HOME/zendesk-cli/config.toml` | Override the config file location. |
| `--format json\|table` | `json` | Output format. JSON is recommended for agents; `table` is best-effort and human-oriented. |

### Output envelope

Every command prints the same stable JSON shape, with the raw Zendesk fields preserved under `data`:

```json
{
  "data":       { "...": "raw Zendesk object or array, fields preserved" },
  "pagination": { "next": "<opaque token or null>", "prev": "<opaque token or null>", "per_page": 100 },
  "meta":       { "count": 42 }
}
```

`pagination.next`/`prev` are **opaque tokens, never full URLs**. To advance, pass the returned `next` value back via `--cursor`:

```sh
# page 1
zendesk-cli tickets list --per-page 100
# → "pagination": { "next": "eyJvI...", ... }

# page 2
zendesk-cli tickets list --per-page 100 --cursor "eyJvI..."
```

`--per-page` is clamped to Zendesk's maximum of 100. Pagination is cursor-based for `tickets list` / `tickets comments` and offset-based for `search` (which is capped at 1000 results / 10 pages by the Zendesk API — surfaced as `meta.result_ceiling`); the opaque token hides this difference.

### Examples

```sh
zendesk-cli tickets list
zendesk-cli tickets get 12345
zendesk-cli tickets comments 12345
zendesk-cli search "type:ticket status:open"
zendesk-cli search "type:ticket assignee:me status<solved"   # "me" = the API token's own account
zendesk-cli --format table tickets list
zendesk-cli --config /path/to/config.toml tickets list
```

## Configuration

The tool reads a single TOML file (it never writes it). Default location is
`~/.config/zendesk-cli/config.toml` (XDG); override with `--config`.

```toml
# ~/.config/zendesk-cli/config.toml
subdomain = "your-subdomain"        # the "acme" in https://acme.zendesk.com
email     = "agent@example.com"     # the Zendesk user the API token belongs to
token     = "your-zendesk-api-token"
```

Authentication uses Zendesk API-token basic auth — `base64("{email}/token:{api_token}")`.
Generate an API token in Zendesk under **Admin Center → Apps and integrations → APIs → Zendesk API → Token access**.

Keep the config readable only by you:

```sh
mkdir -p ~/.config/zendesk-cli
chmod 600 ~/.config/zendesk-cli/config.toml
```

> **Security note.** The API token is the only secret and is the real trust boundary. The recommended deployment posture is to run the consuming agent **sandboxed** so it cannot read the config file or reach `*.zendesk.com` directly — only `zendesk-cli`, run outside that sandbox, can. See `ai/constitution.md` for the full threat model.

## Using with an AI agent

The stable JSON envelope plus the read-only guarantee make `zendesk-cli` safe to
hand to an LLM agent for ticket triage. Lean on Zendesk's **`me`** token — it
resolves to the account the API token belongs to, so it is self-documenting and
survives a name or id change:

```sh
zendesk-cli search "type:ticket assignee:me status<solved"                               # my unsolved tickets
zendesk-cli search "type:ticket assignee:me status<solved order_by:priority sort:desc"   # ranked for triage
zendesk-cli search "type:ticket commenter:me status:open"                                # open tickets I've commented on
```

Per the security note above, run the agent **sandboxed** and `zendesk-cli`
**outside** that sandbox: the agent composes the query and reads the JSON, while
only the CLI ever touches the token or reaches `*.zendesk.com`. Note that a path
under the user's home (where the binary and config typically live) is exactly
what such a sandbox blocks, so the CLI must be invoked with sandboxing disabled.

This repo ships a `zendesk-tickets` [Claude Code](https://claude.com/claude-code)
skill (under `.claude/skills/`) that drives the CLI this way — it translates
natural-language requests into Zendesk search queries and includes a search-keyword
cheatsheet and ready-made triage playbooks.

## Building

Requires a stable Rust toolchain (install via [rustup](https://rustup.rs/)).

```sh
# Standard release build (dynamically linked against the host libc)
cargo build --release
# → target/release/zendesk-cli
```

### Fully static binary (musl)

The shipped artifact is a fully static `x86_64-unknown-linux-musl` binary with pure-Rust TLS (`rustls`), so it has no OpenSSL / system-library dependencies and runs on any Linux host.

```sh
# One-time setup
rustup target add x86_64-unknown-linux-musl
# A C compiler for the musl target is needed to build rustls/ring, e.g. on:
#   Fedora:        sudo dnf install musl-gcc musl-libc-static
#   Debian/Ubuntu: sudo apt install musl-tools

cargo build --release --target x86_64-unknown-linux-musl
# → target/x86_64-unknown-linux-musl/release/zendesk-cli
```

Verify it is fully static:

```sh
file target/x86_64-unknown-linux-musl/release/zendesk-cli   # → "static-pie linked"
ldd  target/x86_64-unknown-linux-musl/release/zendesk-cli   # → "statically linked"
```

### Dependencies

Kept deliberately lean — each crate earns its place:

| Crate | Purpose |
|---|---|
| `clap` (derive) | CLI parsing |
| `ureq` + `rustls` | blocking, pure-Rust HTTP/TLS (no async runtime; small static binary) |
| `base64` | auth header encoding |
| `serde` / `serde_json` | JSON |
| `toml` | config parsing |
| `dirs` | XDG config path |
| `thiserror` | error types |

## Testing

```sh
cargo test            # unit + integration tests (mocked Zendesk responses)
cargo fmt --check     # formatting
cargo clippy -- -D warnings
```

The suite includes the read-only invariant test (fails if any non-GET request is ever issued), auth-header construction, output-envelope shape, and redaction tests asserting the API token never appears in any output — across a successful command, an HTTP error, and a connection error. Real-API runs are manual evidence, not part of the automated suite.

## Project layout

```
zendesk-cli/
├─ src/              # Rust source (CLI, config, GET-only client, pagination, output, commands)
├─ tests/            # integration tests (httpmock-backed)
├─ Cargo.toml
├─ AGENTS.md         # agent/contributor hub
└─ ai/               # specs + project-wide references (architecture, conventions, constitution)
```

## Scope

This version is intentionally **read-only and single-account**. No write/mutating operations, no multi-profile config, no OAuth, no daemon/TUI. Expanding any of these is a deliberate, spec-gated decision (see `ai/constitution.md`).
