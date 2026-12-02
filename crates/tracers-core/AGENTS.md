# AGENTS.md — crates/tracers-core (`tracers-core`)

Node/edge types, canonical IDs, graph storage/indexing, and query
primitives shared by parser/analysis/export.

## Commands

```bash
cargo test -p tracers-core
cargo clippy -p tracers-core --all-targets -- -D warnings
```

## Conventions

- Canonical IDs are the public contract — never renumber or reorder.
- Unresolved relationships are represented explicitly; never claim
  resolution that is only inferred.
- Deterministic output for identical inputs.

## Validation

`cargo test -p tracers-core`; schema in `schemas/graph.schema.json`.
