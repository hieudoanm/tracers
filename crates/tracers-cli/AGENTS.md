# AGENTS.md — crates/tracers-cli (`tracers`)

The `tracers` binary: clap CLI over the analysis crates — `scan`, `graph`,
`callers`, `callees`, `refs`, `deps`, `impact`, `dependents`, `reach`,
`diagnostics`, `path`, `roots`, `cycles`, `communities`, `hubs`, `hotspots`,
`explain`, `affected`, `stats`, `languages`, `frameworks`, `check`, `validate`,
`report`, `wiki`, `merge`, `diagnose`, `serve`, `bench`, `watch`, `diff`,
`ingest`, `definition`, `references`, `sequence`, `diagram`, `docs`, `mcp` — plus config
loading and the embedded `graph_template.html` D3
visualizer.

## Commands

```bash
cargo run -p tracers-cli -- scan .
cargo run -p tracers-cli -- graph . -o graph.html
cargo test -p tracers-cli
```

## Conventions

- CLI owns argument parsing and I/O; graph semantics live in the library
  crates.
- Output must be deterministic for identical inputs.
- `src/graph_template.html` is embedded via `include_str!` — keep it
  self-contained (no external assets).

## Validation

`cargo test -p tracers-cli`; `docs/cli.md` is the subcommand contract.
