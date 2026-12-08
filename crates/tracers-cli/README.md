# tracers-cli

The `tracers` binary: clap CLI over the analysis crates — `scan`, `graph`,
`callers`, `callees`, `refs`, `deps`, `impact`, `path`, `cycles`, `stats`,
`languages`, `check`, `validate` — plus config loading and the embedded
`graph_template.html` D3 visualizer.

## Purpose

Command-line interface for tracers code intelligence — scans repositories,
builds call graphs, and answers structural queries about code.

## Conventions

- CLI owns argument parsing and I/O; graph semantics live in the library
  crates.
- Output must be deterministic for identical inputs.
- `src/graph_template.html` is embedded via `include_str!` — keep it
  self-contained (no external assets).

## Commands

```bash
cargo run -p tracers-cli -- scan .
cargo run -p tracers-cli -- graph . -o graph.html
cargo test -p tracers-cli
cargo clippy -p tracers-cli --all-targets -- -D warnings
cargo fmt -p tracers-cli -- --check
```

## Validation

`cargo test -p tracers-cli`; `docs/cli.md` is the subcommand contract.

See [`AGENTS.md`](AGENTS.md) for the full implementation contract.
