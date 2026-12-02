# Operations — tracers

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
