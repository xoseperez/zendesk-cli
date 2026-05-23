# Conventions

How code is written in this repo. Stable across features.

## Language and runtime

- **Rust** (stable toolchain). Built with Cargo.
- `cargo build --release` produces the shipped single binary.
- Core crates: `clap` (CLI), `ureq` + `rustls` (blocking HTTP, no async runtime — fits static musl), `base64` (auth header), `serde`/`serde_json` (JSON), `toml` (config), `dirs` (XDG path), `thiserror` (errors). Keep the dependency set minimal — every added crate should earn its place against the "lean" goal.

## Style

- Format with `rustfmt` (`cargo fmt`); lint with `cargo clippy` (treat warnings as signal).
- Idiomatic Rust: `Result`-based error handling, no `unwrap()`/`panic!` on recoverable paths (especially anything touching network, config, or user input).
- Model the read-only guarantee in the type system where practical — e.g. an HTTP client wrapper that only offers GET, so a write call is not expressible.

## Tests

- Unit/integration tests live alongside the code (`#[cfg(test)]` modules and/or `tests/`).
- In scope: per-subcommand behavior against mocked/recorded Zendesk responses; auth header construction; output formatting (JSON default, `--format table`); and the read-only assertion test (fails if a non-GET method is issued).
- Real-API runs are manual evidence, not part of the automated suite.

## Commits

- Terse, present-tense imperative subject lines.
- No `--no-verify`; no committed secrets or real Zendesk tokens (use fixtures/redacted data in tests).

## When changing the system

1. Touch the relevant feature spec under `ai/specs/NNN-…/` first; keep requirement IDs stable.
2. Before declaring done: `cargo fmt`, `cargo clippy`, `cargo test` pass, and the read-only invariant still holds.

## See also

- `architecture.md` — how the system fits together
- `constitution.md` — non-negotiables
