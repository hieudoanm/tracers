# 09 — Testing Strategy

- **Rust tests** — `cargo test --workspace`; `fixtures/` per-language
  sources drive parser/analysis tests.
- **Schema** — exported graphs validated against `schemas/`.
- **Explorer** — build check + manual graph interaction.
- **Gates** — clippy `-D warnings`, fmt clean (`rustfmt.toml`).
- **Acceptance:** `cargo test` green; a fixture repo produces the
  expected graph; explorer renders it.
