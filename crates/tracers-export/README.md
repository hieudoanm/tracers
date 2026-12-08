# tracers-export

Deterministic JSON/DOT/SVG export of the code graph plus the graph JSON
schema (`dot.rs`, `export.rs`, `import.rs`, `serialize.rs`, `tests.rs`,
`types.rs`).

## Purpose

Exports the tracers code graph to multiple formats — JSON, DOT, and SVG —
with deterministic, byte-stable output for identical graphs.

## Conventions

- Output must be byte-stable for identical graphs — no timestamps, no
  hash-order dependence.
- `schemas/graph.schema.json` at repo root is the JSON contract.

## Commands

```bash
cargo test -p tracers-export
cargo clippy -p tracers-export --all-targets -- -D warnings
cargo fmt -p tracers-export -- --check
```

## Validation

`cargo test -p tracers-export`; `tracers graph --format json|dot|svg`.

See [`AGENTS.md`](AGENTS.md) for the full implementation contract.
