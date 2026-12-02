# AGENTS.md — crates/tracers-export (`tracers-export`)

Deterministic JSON/DOT/SVG export of the code graph plus the graph JSON
schema (`dot.rs`, `export.rs`, `import.rs`, `serialize.rs`, `tests.rs`,
`types.rs`).

## Commands

```bash
cargo test -p tracers-export
cargo clippy -p tracers-export --all-targets -- -D warnings
```

## Conventions

- Output must be byte-stable for identical graphs — no timestamps, no
  hash-order dependence.
- `schemas/graph.schema.json` at repo root is the JSON contract.

## Validation

`cargo test -p tracers-export`; `tracers graph --format json|dot|svg`.
