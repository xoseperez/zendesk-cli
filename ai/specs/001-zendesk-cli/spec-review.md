# Spec Review — 001-zendesk-cli

## Summary

The 001 spec is in good shape as a founding feature spec. It has a clear problem, narrow v1 surface, strong non-goals, and it aligns closely with the constitution's core boundaries: Rust, one TOML config, read-only Zendesk access, no daemon/TUI, single account, and API-token auth.

The strongest parts are:

- The read-only invariant is explicit and testable. `spec.md` RQ-003 matches the constitution's GET-only requirement.
- The command surface is intentionally small: `tickets list`, `tickets get`, `tickets comments`, and `search` are enough for a useful v1 without becoming an admin CLI.
- The requirements table is reviewer-friendly. Each requirement has an ID, verification method, and evidence artifact.

## Main Gaps

### 1. The TOML config question is already answered elsewhere

`spec.md` says TOML should be confirmed during `/plan`, but `ai/constitution.md` already mandates one TOML config file. Treat this as decided and remove it from open questions.

### 2. JSON output shape needs a decision before implementation

`spec.md` leaves raw Zendesk JSON vs normalized envelope open. This is the most important planning decision.

Recommendation: default to a stable CLI envelope that preserves raw Zendesk payload under a field, for example:

```json
{
  "data": {},
  "pagination": {},
  "meta": {}
}
```

This gives scripts consistency while still letting agents inspect original Zendesk fields.

### 3. Credential leakage requirement should include error paths

RQ-006 and RQ-007 cover logs/stdout and config-dumping, but Zendesk URLs may contain the subdomain, query text, ticket IDs, and error context. Since the constitution says subdomain, email, and token must never appear in stdout, logs, or errors, the plan should explicitly require redaction/sanitization for errors from HTTP, config, and auth paths.

### 4. "Single self-contained binary" needs careful wording

RQ-004 says `ldd`/`file` confirms a "static-ish footprint." That is a little squishy. If this uses `reqwest` with native TLS, the binary may still dynamically link system TLS/libc pieces depending on target.

The plan should define whether "self-contained" means "one executable artifact, no interpreter/runtime" or "fully static binary." Those are different promises.

### 5. Pagination should specify which Zendesk pagination model v1 uses

The spec says `--page` / `--per-page`, but Zendesk has endpoint-dependent pagination behavior. If v1 intentionally uses offset pagination only, say so. If cursor pagination matters later, exclude it or design the output envelope to expose `next_page`, `previous_page`, or cursor metadata.

## Small Cleanup

There is a wording typo or stale product-specific phrase in the non-goals: "sandboxing hermes off the config path." It makes sense with the constitution's `hermes` threat model, but capitalizing it or phrasing it as "the consuming agent" would be clearer.

## Readiness

The spec is ready for `/plan` after resolving two decisions:

- JSON output contract.
- Meaning of "single self-contained binary."

The rest can be handled cleanly in the plan: module boundaries, redaction rules, pagination mapping, dependency choices, and the GET-only test strategy.
