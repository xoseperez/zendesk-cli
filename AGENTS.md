# zendesk-cli — agent hub

> A lean **Rust** CLI (single binary + one TOML config file) that lets an AI agent **read** from a Zendesk account via the [Zendesk API](https://developer.zendesk.com/api-reference/). Read-only by design — no write/mutating operations. Configured for a single Zendesk account with API-token auth.

Start here. Deep references live under `ai/`.

## 1. Commands

```sh
# Build / dev
cargo build --release      # produce the shipped binary
cargo fmt                  # format
cargo clippy               # lint
cargo test                 # run the test suite

# Run (after build) — binary is `zendesk-cli`
zendesk-cli tickets list             # list tickets (single page; --per-page/--cursor)
zendesk-cli tickets get <id>         # fetch one ticket
zendesk-cli tickets comments <id>    # read a ticket's comments
zendesk-cli search "<query>"         # unified Zendesk search
#   global flags: --format json|table  (default json),  --config <path>
```

## 2. Testing

`cargo test` runs unit/integration tests against mocked/recorded Zendesk responses: per-subcommand behavior, auth-header construction, output formatting (JSON + table), and the **read-only invariant test** that fails if any non-GET request is issued. Real-API runs are manual evidence, not part of the automated suite.

## 3. Project structure

```
zendesk-cli/
├─ src/              # Rust source (CLI parsing, config, GET-only client, formatters)
├─ tests/            # integration tests
├─ Cargo.toml
├─ AGENTS.md         # this file
└─ ai/               # specs + project-wide references
```

See `ai/architecture.md` for the full topology.

## 4. Code style

Idiomatic Rust, `rustfmt` + `clippy`, `Result`-based error handling (no `unwrap`/`panic!` on network/config/input paths). The read-only guarantee is modeled in the type system — the HTTP client wrapper only offers GET. Full details: `ai/conventions.md`.

## 5. Git workflow

- Terse, present-tense imperative commit subjects.
- No `--no-verify`; no force-push to `main`.
- No committed secrets or real Zendesk tokens (use redacted fixtures in tests).

## 6. Boundaries

Hard rules from `ai/constitution.md`. Bending any of these requires an explicit decision in a feature's `review-response.md`:

- **No write/mutating Zendesk calls** — the client exposes GET only; writes must not be expressible.
- **Credentials never logged** — subdomain/email/token must not appear in logs, stdout, or errors.
- **Lean footprint** — single binary + one config file; justify every added dependency.
- **Single account, API-token auth, no daemon/TUI** in this version — expanding any of these is spec-gated.

## Where to find what

- **System topology** → `ai/architecture.md`
- **Coding standards** → `ai/conventions.md`
- **Non-negotiables** → `ai/constitution.md`
- **Per-feature work** → `ai/specs/NNN-…/`

## Workflow for a new feature

1. `/specify <slug>` → creates `ai/specs/NNN-<slug>/spec.md`, fills it interactively.
2. `/plan NNN-<slug>` → drafts `plan.md` after reading the spec and grounding in code.
3. `/check NNN-<slug>` → runs a soft readiness audit of requirement coverage and verification evidence before requesting review.
4. `/review-request NNN-<slug>` → drafts `review-request.md`: a prompt for an **independent third-party agent** to read the spec/plan/constitution and produce `review-response.md`. **Human gate before code is written.**
5. Back in the original session, process `review-response.md`: update `spec.md` / `plan.md` / `tasks.md` as needed, then implement.
