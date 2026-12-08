# tracers-analysis

Symbol indexing, module/call/dependency resolution, and graph construction
(`config/`, `framework/`, `graph/`, `index/`, `resolve/` module dirs).

## Purpose

Builds the unified dependency/call graph for tracers — resolves symbols,
modules, calls, and dependencies across 15 target languages.

## Conventions

- Resolution must be deterministic; ambiguous matches resolve explicitly
  or stay unresolved — never guess silently.
- Keep the engine independent of the visualisation layer.

## Commands

```bash
cargo test -p tracers-analysis
cargo clippy -p tracers-analysis --all-targets -- -D warnings
cargo fmt -p tracers-analysis -- --check
```

## Validation

`cargo test -p tracers-analysis`; end-to-end via `tracers scan`/`graph`.

See [`AGENTS.md`](AGENTS.md) for the full implementation contract.
