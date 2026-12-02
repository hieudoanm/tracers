# AGENTS.md — crates/tracers-analysis (`tracers-analysis`)

Symbol indexing, module/call/dependency resolution, and graph construction
(`config/`, `framework/`, `graph/`, `index/`, `resolve/` module dirs).

## Commands

```bash
cargo test -p tracers-analysis
cargo clippy -p tracers-analysis --all-targets -- -D warnings
```

## Conventions

- Resolution must be deterministic; ambiguous matches resolve explicitly
  or stay unresolved — never guess silently.
- Keep the engine independent of the visualisation layer.

## Validation

`cargo test -p tracers-analysis`; end-to-end via `tracers scan`/`graph`.
