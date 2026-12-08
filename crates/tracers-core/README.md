# tracers-core

Node/edge types, canonical IDs, graph storage/indexing, and query primitives
shared by `tracers-parser`, `tracers-analysis`, and `tracers-export`. Pure
Rust library — no language toolchains, no network, no LLM dependency.

## Purpose

`tracers-core` is the graph foundation of the tracers code intelligence
platform. It defines:

- **Node/edge types** — symbols, calls, imports, dependencies, references
- **Canonical IDs** — stable, language-independent identifiers for every
  graph element (the public contract — never renumber or reorder)
- **Graph storage** — in-memory index with deterministic iteration order
- **Query primitives** — callers, callees, impact, cycles, paths, refs, deps

## Usage

```rust
use tracers_core::{Graph, NodeId, EdgeId, NodeKind, EdgeKind};

let mut graph = Graph::new();
let main = graph.add_node(NodeKind::Function, "main", "src/main.rs");
let foo = graph.add_node(NodeKind::Function, "foo", "src/foo.rs");
graph.add_edge(EdgeKind::Calls, main, foo);
```

## Conventions

- Canonical IDs are the public contract — never renumber or reorder.
- Unresolved relationships are represented explicitly; never claim
  resolution that is only inferred.
- Deterministic output for identical inputs.
- Keep the core engine independent of the visualisation layer.
- Errors are typed; no silent fallbacks.

## Commands

```bash
cargo test -p tracers-core
cargo clippy -p tracers-core --all-targets -- -D warnings
cargo fmt -p tracers-core -- --check
```

## Validation

`cargo test -p tracers-core`; schema in `schemas/graph.schema.json`.

See [`AGENTS.md`](AGENTS.md) for the full implementation contract.
