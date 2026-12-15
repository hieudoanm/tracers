# AGENTS.md — tracers

Tracers is a high-performance, multi-language code intelligence and graph
analysis tool written in Rust. It builds a unified graph of a repository's
symbols, calls, and dependencies for 40 languages — 15 primary adapters
(TypeScript/TSX, JavaScript/JSX, Python, Go, Rust, Kotlin, Swift, Java, C#,
PHP, Ruby, C, C++, Dart, Scala, R) plus a generic tree-sitter adapter
covering Zig, MATLAB, GDScript, Bash, Lua, Haskell, OCaml, Elixir, Julia,
PowerShell, F#, Erlang, Pascal, Fortran, Common Lisp, Solidity, VB.NET,
Nix, Prisma, GraphQL, Protocol Buffers, Razor, and opt-in Markdown.

The full implementation specification lives in `docs/` — read the relevant
file before working in that area:

- [`docs/spec.md`](docs/spec.md) — overview, principles, technology stack, repository structure
- [`docs/requirements.md`](docs/requirements.md) — functional requirements (discovery, parsing, graph model, resolution, queries, impact analysis) and the per-language adapter contract
- [`docs/cli.md`](docs/cli.md) — `tracers` CLI subcommand spec and JSON graph format
- [`docs/quality.md`](docs/quality.md) — performance targets, testing strategy, security, configuration
- [`docs/delivery.md`](docs/quality.md) — documentation, CI/release, milestones, acceptance criteria
- [`docs/agents.md`](docs/agents.md) — coding-agent workflow and framework awareness notes

## Structure

- `crates/tracers-cli` — clap CLI (`scan`, `graph`, `callers`, `callees`, `refs`, `deps`, `impact`, `dependents`, `reach`, `diagnostics`, `path`, `roots`, `cycles`, `communities`, `hubs`, `hotspots`, `explain`, `affected`, `stats`, `languages`, `frameworks`, `check`, `validate`, `report`, `wiki`, `merge`, `diagnose`, `serve`, `bench`, `watch`, `diff`, `ingest`, `definition`, `references`, `sequence`, `diagram`, `docs`, `mcp`), config loading, embedded `graph_template.html` D3 visualizer
- `crates/tracers-core` — node/edge types, canonical IDs, graph storage/indexing, queries
- `crates/tracers-parser` — file discovery, language detection, Tree-sitter adapters
- `crates/tracers-analysis` — symbol indexing, module/call/dependency resolution, graph construction
- `crates/tracers-export` — deterministic JSON/DOT/SVG export + schema
- `examples/` — per-language test fixtures; `schemas/graph.schema.json`; `tests/`; `packages/landing`

## Commands

```bash
cargo build && cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

## Conventions

- Deterministic output for identical inputs; unresolved relationships are
  represented explicitly — never claim resolution that is only inferred.
- Keep the core engine independent of the visualisation layer; external
  language toolchains are optional and must degrade gracefully.
- No LLM/cloud/paid-API dependency for core functionality; prefer local
  analysis.
- Working functionality over placeholder architecture — no fake features,
  empty handlers, or hard-coded results.

## Validation

`cargo test --workspace` green; new graph semantics covered by unit tests and
language fixtures per `docs/quality.md`.
