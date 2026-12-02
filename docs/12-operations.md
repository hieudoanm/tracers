# 12 — Operations

See `docs/spec.md`, `docs/cli.md`, `docs/quality.md`, `docs/delivery.md`
for details.

- **Determinism:** same repo → same graph; don't introduce
  nondeterministic ordering in analysis/export.
- **Schema stability:** `schemas/` is the export contract — version it
  when the model changes.
- **Tree-sitter grammars:** parser updates flow through
  `tracers-parser`; keep per-language fixtures green.
- **Toolchain pins:** `rust-toolchain.toml`/`rustfmt.toml` are pinned —
  match them.
- **Rollback:** release binaries immutable; Pages redeploys from
  `master`.
