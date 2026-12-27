# crates/ — tracers Rust workspace

The Rust workspace behind tracers — the parsing/analysis/export pipeline behind
the tracing CLI.

Members of the root Cargo workspace. Clients (CLI, desktop, extensions, landing)
never reimplement shared logic — they consume these crates.

| Crate                                   | Kind               | Purpose                                                            |
| --------------------------------------- | ------------------ | ------------------------------------------------------------------ |
| [`tracers-analysis`](tracers-analysis/) | library            | Symbol resolution, graph construction and caching for Tracers      |
| [`tracers-cli`](tracers-cli/)           | binary (`tracers`) | Command-line interface for Tracers                                 |
| [`tracers-core`](tracers-core/)         | library            | Core graph model, stable identities and query engine for Tracers   |
| [`tracers-export`](tracers-export/)     | library            | Deterministic graph export formats for Tracers                     |
| [`tracers-parser`](tracers-parser/)     | library            | Repository discovery and tree-sitter syntax extraction for Tracers |

## Layering

```
tracers-analysis ──┐
tracers-cli      ──┤
tracers-export   ──┼─▶ tracers-core
tracers-parser   ──┘  (plus transitive dependents)
```

`tracers-core` owns the shared logic; consumers stay thin shells over it.

## Commands

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run -p tracers-cli    # run the CLI
```
