# Plan Review — 001-zendesk-cli

## Summary

The plan is directionally strong: it preserves the GET-only invariant as a structural client boundary, picks a lean blocking HTTP stack, gives every requirement an implementation and verification path, and turns the earlier spec-review questions into concrete choices.

However, there is one blocker before implementation: the current output contract can leak the Zendesk subdomain, which the constitution treats as a credential. Fix that first, then the rest is mostly tightening dependencies, pagination semantics, and test tasks.

## Findings

### 1. Blocker — Raw Zendesk output conflicts with credential redaction

`spec.md` now says the JSON envelope preserves raw Zendesk fields under `data`, and `plan.md` carries that through in `Envelope{data,pagination,meta}`. Zendesk responses commonly include `url` fields such as `https://{subdomain}.zendesk.com/api/v2/...`; search results also include result URLs. Because the constitution and RQ-006 say the **subdomain, email, and token** must never appear in stdout, stderr, logs, or errors, preserving raw payloads unmodified can violate the credential rule on successful JSON output, not just error paths.

Recommended fix:

- Change the output contract to "Zendesk fields preserved after credential redaction."
- Add a recursive output sanitizer before rendering JSON or table output.
- Redact any string containing the configured Zendesk host, auth header material, email, or token.
- Add tests with mocked Zendesk bodies that include `url` fields containing the subdomain, then assert stdout/stderr never contain the subdomain/email/token.

This affects `spec.md`, `plan.md`, and `tasks.md`; otherwise RQ-005 and RQ-006 are in tension.

### 2. Blocker — Cursor pagination must not expose `links.next` URLs

`plan.md` says `extract_cbp()` reads `links.next` / `meta.after_cursor` into `pagination.next`. Zendesk cursor responses include `links.next` as a full URL, which includes the subdomain. Exposing that URL in the envelope would violate RQ-006.

Recommended fix:

- Define `pagination.next` and `pagination.prev` as cursor tokens only, never full URLs.
- For cursor pagination, use `meta.after_cursor` and `meta.before_cursor`.
- For offset pagination, parse the page number from `next_page` / `previous_page` and expose only the page token.
- Add tests proving `pagination.next` does not contain `zendesk.com`, `https://`, or the configured subdomain.

Official Zendesk docs confirm cursor responses include both cursor metadata and full pagination links; the implementation should choose the cursor metadata path.

### 3. High — Redaction wraps only token/auth, but subdomain and email are also confidential

The plan defines `Config { subdomain: String, email: String, token: Redacted }` and stores only the auth header as `Redacted`. That leaves two constitution-protected fields as normal strings that can leak through accidental `Debug`, validation errors, config errors, table output, or future logs.

Recommended fix:

- Use redacted wrappers for all three credential fields, not just token.
- Avoid deriving `Debug` for `Config`, `ZendeskClient`, and any error variant that can hold credential-derived data.
- Provide narrow accessors such as `subdomain.expose()` only at the URL construction boundary.
- Make redaction tests cover success output, HTTP errors, config validation errors, and CLI parse/config-load failures where possible.

### 4. Medium — Dependency list is missing base64/auth detail

The plan specifies the auth header as `Basic base64("{email}/token:{token}")`, but the dependency list does not include a base64 crate. Rust's standard library does not provide base64 encoding.

Recommended fix:

- Either add a small `base64` dependency explicitly, or use `ureq`'s basic-auth support if the selected version provides the exact header needed.
- In either case, make the implementation plan say how the header is generated, because RQ-001 depends on exact behavior.

### 5. Medium — `ureq` + `rustls` needs explicit Cargo feature choices

The plan chooses `ureq` for a lean static musl binary, which is reasonable, but the task list says only `ureq+rustls`. To protect RQ-004, the actual Cargo dependency should explicitly disable unwanted defaults and enable only the required TLS/JSON features for the chosen `ureq` version.

Recommended fix:

- Add a task to pin the `ureq` feature set in `Cargo.toml`.
- Add a check that `cargo tree` contains no OpenSSL/native-tls dependency.
- Keep the architecture/conventions update in the plan, since they still mention `reqwest`.

### 6. Medium — Redaction tests should include successful responses, not only errors

`tasks.md` currently scopes `tests/redaction.rs` to HTTP 500 and connection errors. Because Zendesk success payloads can include account URLs, this is not enough.

Recommended fix:

- Extend `tests/redaction.rs` to run at least one successful command whose mocked body includes subdomain-bearing `url` fields.
- Assert stdout and stderr exclude subdomain, email, token, and the encoded auth header.
- Keep the existing induced-error cases.

## Smaller Notes

- The unified `--cursor` interface is a good agent-facing choice. Keep it, but document that the value is a CLI token, not necessarily Zendesk's original URL.
- The table column defaults are reasonable for v1. Search table mode being best-effort is fine as long as JSON remains the recommended machine path.
- Fully static musl is now a strict requirement. The open question about target triple/toolchain should be resolved before coding, because it can change CI/build instructions.
- `cargo init --bin` should be fine if the repo has no existing Cargo package, but implementation should check for existing files before running it.

## Recommended Plan Edits

- Update the output section to introduce a recursive `sanitize_output(value, credentials)` step before rendering.
- Change `Redacted`/credential modeling so subdomain, email, token, and auth header are all protected from `Debug`/`Display`.
- Define pagination tokens as sanitized cursors/page numbers only; never emit Zendesk `next_page` or `links.next` URLs.
- Add `base64` or explicit `ureq` basic-auth behavior to dependencies/tasks.
- Add `cargo tree` / native TLS absence check to RQ-004 evidence.
- Expand redaction tests to include successful payloads containing Zendesk URLs.

## Readiness

Not ready for implementation until the output/redaction conflict is resolved. After that, the plan should be ready: the module split, command surface, requirement coverage, and verification flow are coherent.
