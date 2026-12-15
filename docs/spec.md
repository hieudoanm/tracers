# Tracers — Specification

Extracted from `AGENTS.md`.

---

## 1. Project Overview

Build **Tracers**, a high-performance, multi-language code intelligence and graph analysis tool.

Tracers analyses source code repositories and builds a unified graph of their internal structure and relationships. Developers should be able to understand how a codebase is organised, follow function call chains, inspect dependencies, explore symbol references, and determine the impact of code changes.

The target programming languages are:

1. C
2. C++
3. C#
4. Dart
5. Go
6. Java
7. Kotlin
8. PHP
9. Python
10. R
11. Ruby
12. Rust
13. Scala
14. Swift
15. TypeScript

The primary implementation language is **Rust**.

The project must be production-oriented, modular, deterministic, testable, efficient, and suitable for open-source distribution.

Do not build a generic graph editor. Tracers is specifically a source-code analysis tool.

## 2. Implementation Principles

Follow these principles throughout implementation:

- Implement working functionality rather than producing a design document or placeholder architecture.
- Prefer simple, maintainable abstractions over unnecessary frameworks.
- Use Rust for the core engine, graph representation, analysis orchestration, and CLI.
- Use Tree-sitter for broad, incremental syntax parsing across the supported languages.
- Use language-specific semantic analysis when syntax alone cannot resolve symbols or function calls.
- Do not claim that a relationship is resolved when it is only inferred from syntax.
- Represent unresolved and partially resolved relationships explicitly.
- Produce deterministic results for identical source trees and configuration.
- Handle malformed source files, missing dependencies, and unsupported syntax without unnecessarily aborting an entire repository scan.
- Keep the core engine independent of the visualisation layer.
- Prefer local analysis and do not upload source code to external services.
- Do not require an LLM, cloud service, or paid API for core functionality.
- Avoid unnecessary runtime dependencies and heavyweight infrastructure.
- Do not implement fake features, empty handlers, or hard-coded sample results as substitutes for real analysis.
- Follow a test-first approach for graph semantics and language adapters.
- Keep documentation consistent with actual implementation.

## 3. Technology Stack

Use the following stack, verifying current stable and mutually compatible versions before implementation.

### Core

- Rust stable toolchain.
- Cargo workspaces only where separate crates provide clear architectural value.
- `clap` for CLI parsing and help output.
- `serde` and `serde_json` for graph serialization.
- `petgraph` for graph algorithms where appropriate.
- `ignore` for repository file discovery and Git ignore rules.
- `walkdir` only if a specific traversal requirement is not adequately covered by the chosen discovery library.
- `rayon` for CPU-bound parallel processing where it improves performance.
- `thiserror` for structured library errors.
- `anyhow` for application-level error propagation.
- `tracing` and `tracing-subscriber` for diagnostics and configurable logging.
- `blake3` or another justified, stable hashing implementation for content fingerprints and cache keys.
- `insta` where snapshot testing is useful.

Avoid adding dependencies without a concrete requirement.

### Parsing

Use Tree-sitter with maintained grammars for:

- TypeScript and TSX.
- JavaScript and JSX where required to analyse JavaScript files inside TypeScript-oriented projects.
- Python.
- Go.
- Rust.
- Kotlin.
- Swift.
- Java.
- C#.
- PHP.
- Ruby.

Treat JavaScript/JSX as an optional companion to TypeScript support, not as an additional primary target language.

Pin compatible grammar and runtime versions. Hide parser implementation details behind a common internal interface.

### Semantic analysis

Use native language tooling where it materially improves correctness.

- **TypeScript:** TypeScript Compiler API for module resolution, symbol identity, types, references, and call resolution.
- **Python:** Python AST and symbol-table facilities initially, with optional integration of additional static-analysis tooling when justified.
- **Go:** `go/parser`, `go/ast`, `go/types`, and the Go module/package loading facilities as appropriate.
- **Rust:** `syn` for syntax-level enrichment when useful; investigate rust-analyzer or compiler-assisted analysis for reliable semantic resolution.
- **Kotlin:** Kotlin PSI and Analysis API or another maintained Kotlin semantic-analysis integration.
- **Swift:** SwiftSyntax and SourceKit or compiler-assisted indexing for semantic information.
- **Java:** Javac / Java compiler symbols and classpath analysis where feasible.
- **C#:** Roslyn-based analysis facilities where feasible.
- **PHP:** PHP parser reflection and AST facilities where feasible.
- **Ruby:** Prism / Ruby AST facilities where feasible.

Do not pretend these language integrations are equivalent in complexity. Build a common contract around them while allowing different levels of semantic precision.

External tools must be optional for basic syntax analysis. Detect their availability, report their capabilities, and provide clear diagnostics when deeper analysis cannot run.

Do not bundle large language toolchains into the initial distribution unless there is a compelling, documented reason.

### Visualisation

The core engine remains focused on the Rust CLI and machine-readable graph output, while providing an embedded, standalone visual explorer:

- Embedded `graph_template.html` bundled into `tracers-cli` and emitted to `.tracers/graph.html` on `tracers scan --write-tracers-dir`.
- Powered by D3.js (`d3-force`) and HTML5 Canvas 2D for high performance (60 FPS on 2,700+ nodes, 7,600+ edges) and an Obsidian-style aesthetic.
- Interactive ego-network hover/selection, degree-based node scaling, live search, node/edge type filtering, and physics tuning.
- Decoupled from the core engine: the core produces standard deterministic JSON (`graph.json`).

## 4. Repository Structure

Start with a maintainable Rust workspace. Use a single crate for closely related modules and split functionality into workspace crates only when the separation has clear benefits.

Suggested structure:

    tracers/
    ├── Cargo.toml
    ├── Cargo.lock
    ├── rust-toolchain.toml
    ├── README.md
    ├── LICENSE
    ├── CONTRIBUTING.md
    ├── Makefile
    ├── .gitignore
    ├── .github/
    │   └── workflows/
    │       └── ci.yaml
    ├── crates/
    │   ├── tracers-cli/
    │   │   ├── src/
    │   │   │   ├── cli/             # Modular subcommands (scan, graph, queries, validate)
    │   │   │   ├── graph_template.html # Embedded D3-force Canvas visualizer
    │   │   │   └── main.rs
    │   ├── tracers-core/
    │   ├── tracers-parser/
    │   │   └── src/adapters/        # 10 Tree-sitter language adapters
    │   ├── tracers-analysis/
    │   │   └── src/
    │   │       ├── graph/           # Modular graph construction & edge extraction
    │   │       └── resolve/         # Modular symbol, module & import resolution
    │   └── tracers-export/
    ├── schemas/
    │   └── graph.schema.json
    ├── examples/
    │   ├── typescript/
    │   ├── python/
    │   ├── go/
    │   ├── rust/
    │   ├── kotlin/
    │   ├── swift/
    │   ├── java/
    │   ├── csharp/
    │   ├── php/
    │   └── ruby/
    ├── tests/
    └── docs/

This is the repository structure. Every crate contains implemented functionality and comprehensive tests.

### Module responsibilities

**tracers-cli**

- CLI arguments and commands (partitioned in `src/cli/` into `scan`, `graph`, `queries`, and `validate`).
- Configuration loading.
- Progress reporting.
- Exit codes and user-facing diagnostics.
- Invoking the analysis pipeline.
- Standalone D3-force Canvas visual explorer (`graph_template.html`).

**tracers-core**

- Stable node and edge types.
- Canonical IDs.
- Source locations.
- Graph storage and indexing.
- Graph validation.
- Graph query interfaces.
- Analysis capability and confidence metadata.

**tracers-parser**

- File discovery integration.
- Language detection.
- Tree-sitter parser registry.
- Syntax extraction across 40 languages — 15 primary adapters plus a generic tree-sitter adapter (see `tracers languages` for the live capability matrix).
- Source location mapping.
- Parser diagnostics.

**tracers-analysis**

- Language adapters.
- Symbol indexing.
- Module resolution (`src/resolve/`).
- Call resolution.
- Reference analysis.
- Dependency analysis.
- Graph construction (`src/graph/`).
- Cross-file and cross-language relationships.
- Incremental analysis orchestration (syntax cache).

**tracers-export**

- JSON export.
- JSON schema compatibility.
- Optional DOT and SVG exports when implemented correctly.
- Deterministic serialization.
