# Constitution

Non-negotiable rules. Violating any of these requires an explicit, documented decision in a feature's `review-response.md` — not a quiet workaround.

## Stack

- **Rust** is the implementation language. The deliverable is a single self-contained binary.
- One **TOML configuration file** (default `~/.config/zendesk-cli/config.toml`, XDG). No runtime/interpreter dependencies; keep the dependency tree lean.

## Assets / data

- **No write/mutating Zendesk API calls.** The binary must be structurally incapable of POST/PUT/DELETE, status changes, comment/message sends, macro application, or any side-effecting Zendesk operation. The HTTP client surface exposes GET only. (See `ai/specs/001-zendesk-cli` RQ-003.)
- **The API token never leaks.** The Zendesk **API token** is the only secret: it must never be written to logs, stdout, stderr, or error messages, and **no subcommand or flag dumps it** (no `--show-config` echoing the token). It is wrapped in a redacted newtype and lives only in the request `Authorization` header — it never appears in Zendesk read responses.
- **Subdomain and email are non-secret operational data**, not credentials. They appear throughout Zendesk payloads (`url` fields, requester/author emails) as legitimate data the agent needs, so response bodies pass through unmodified rather than being sanitized. *(Decision recorded 2026-05-22 after the 001 plan review surfaced that redacting the subdomain would corrupt the data and buys nothing under the trusted-but-fallible + sandboxed-egress threat model.)*
- No secrets committed to the repo.

## Threat model & credential confidentiality

The consuming agent (`hermes`) is treated as **trusted but fallible**: the goal is to prevent *accidental* writes, not to defeat an adversary actively trying to bypass the tool. This is what makes the read-only CLI a meaningful control rather than theater.

The principle still holds that **token confidentiality is the real boundary**: a read-only CLI is only worth anything if the agent can't trivially take the token and call Zendesk directly. Given the trusted-but-fallible model we accept normal file permissions on the config as sufficient *primary* protection, with the following defense-in-depth, which is a **deployment/operational concern, not a feature of this binary**:

- The recommended posture is to run the agent **sandboxed** (pi-sandbox style: landlock/bubblewrap/namespaces) so the agent's process cannot read `~/.config/zendesk-cli/` and has **no direct network egress to `*.zendesk.com`** — only the `zendesk` CLI, run outside that sandbox, can. The agent invokes read queries; it never sees the token or reaches Zendesk on its own.

Embedding credentials in the binary is explicitly rejected — `strings` defeats it and it breaks rotation.

## Process

- No `--no-verify` commits; no force-push to `main`.
- The "read-only" guarantee is verified, not assumed: there must be a test that fails if any non-GET request is ever issued.

## Scope

The project intentionally does NOT ship (in the current version):

- Any write/modify capability against Zendesk (ticket edits, status changes, replies/comments, user/org mutations).
- Multi-account / multi-profile config (single account only).
- OAuth flows (API-token auth only for now).
- A long-running service/daemon or interactive TUI.

Adding any of these requires a feature spec that justifies the scope expansion, not a drive-by change. Lifting the read-only restriction in particular is a deliberate, spec-gated decision.
