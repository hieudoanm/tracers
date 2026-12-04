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

---

## Build & test

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
make            # Makefile targets where defined
```

## Fixtures & schema

- `fixtures/` — per-language sources for parser/analysis tests.
- `schemas/` — graph schema; bump/version when the model changes.

## Releases & deploys

CI builds release binaries and deploys `packages/landing` to GitHub
Pages. Explorer assets are static.

## Debugging

- Parse gaps: check the Tree-sitter grammar + fixture coverage for the
  language.
- Missing edges: trace through `tracers-analysis` relation builders.
- Export issues: validate output against `schemas/`.
