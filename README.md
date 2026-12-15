# tracers

[![CI](https://github.com/hieudoanm/tracers/actions/workflows/ci.yaml/badge.svg?branch=master)](https://github.com/hieudoanm/tracers/actions/workflows/ci.yaml?branch=master) [![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Topics: `code-analysis`, `static-analysis`, `tree-sitter`, `rust`, `cli`, `graph`

![Tracers — Code Intelligence Graph Analysis](assets/branding/png/og.png)

**Live demo:** <https://hieudoanm.github.io/tracers/>

![tracers demo](assets/demo/gif/demo.gif)

Tracers is a high-performance, multi-language code intelligence and graph analysis tool. It analyses source code repositories and builds a unified graph of their internal structure and relationships, enabling developers to understand codebase organization, follow function call chains, inspect dependencies, explore symbol references, and determine the impact of code changes.

## Table of Contents

- [Features](#features)
- [Get Started](#get-started)
- [Usage](#usage)
- [Interactive Visual Graph Explorer](#interactive-visual-graph-explorer)
- [CLI Reference](#cli-reference)
- [Architecture](#architecture)
- [Language Support](#language-support)
- [Configuration](#configuration)
- [Graph Schema](#graph-schema)
- [Development](#development)
- [Contributing](#contributing)
- [Acknowledgments](#acknowledgments)
- [License](#license)

## Features

- **Multi-language support**: 40 languages via Tree-sitter — TypeScript/TSX, JavaScript/JSX, Python, Go, Rust, Kotlin, Swift, Java, C#, PHP, Ruby, C, C++, Dart, Scala, R, Zig, MATLAB, GDScript, Bash, Lua, Haskell, OCaml, Elixir, Julia, PowerShell, F#, Erlang, Pascal, Fortran, Common Lisp, Solidity, VB.NET, Nix, Prisma, GraphQL, Protocol Buffers, Razor, and Markdown (opt-in via `--language markdown`)
- **Framework detection**: Detects React, Vue, Angular, Express, Next.js, NestJS, Svelte, SvelteKit, Nuxt, Hono, tRPC, Prisma, and Drizzle ORM
- **Interactive Visual Explorer**: Built-in Obsidian-style graph view powered by D3.js & HTML5 Canvas with real-time physics, ego-network hover, search, and filtering
- **Syntax-level analysis**: Tree-sitter based parsing across all supported languages
- **Graph queries**: Find callers, callees, references, dependencies, and impact
- **Community detection**: Deterministic Louvain clustering surfaces subsystems; `graph.html` can colour nodes by community
- **Hotspot analysis**: `tracers hubs`, `tracers hotspots`, and `tracers explain` surface god nodes, coupling, and per-symbol detail
- **Change impact**: `tracers affected` reports the static dependents of files changed relative to a git ref
- **Architecture findings**: `tracers diagnose` runs deterministic rules (cycles, hubs, concentration, internal leaks, complexity, unresolved edges, duplicates) with `--fail-on` for CI gating
- **Markdown report**: `tracers report` generates a composed GRAPH_REPORT-style document — communities, hubs, hotspots, cycles, entry points
- **Wiki & docsify export**: `tracers wiki` writes a browsable Markdown site with one page per node; `--docsify` emits a publishable GitHub Pages site
- **Cross-repo merge**: `tracers merge` namespaces and stitches exported graphs, resolving cross-repo calls where unambiguous
- **HTTP query API**: `tracers serve` exposes callers/callees/impact/path/communities over JSON HTTP for agents and dashboards
- **MCP server parity**: `tracers mcp` exposes every analysis command (communities, hubs, diagnose, report, …) as MCP tools, with opt-in JSONL query telemetry
- **Live watch mode**: `tracers watch` rebuilds the graph on file changes and reports node/edge diffs
- **Graph diff**: `tracers diff` compares two exported graphs — added/removed nodes and edges, degree changes, cycle delta
- **SCIP ingest**: `tracers ingest` converts rust-analyzer/scip-typescript-style indexes into graph documents for cross-repo merging
- **LSP-style queries**: `tracers definition` / `tracers references` answer go-to-definition and find-usages; `tracers sequence` renders call paths as Mermaid diagrams
- **Typed Mermaid diagrams**: `tracers diagram` renders flowchart/class/pie/mindmap/layered/dataflow/radial/lifecycle/workflow/sequence/architecture views over the graph
- **Document ingest**: `tracers docs` turns Markdown/text files into `document` nodes with link and symbol-mention edges for `tracers merge`
- **SARIF findings**: `tracers diagnose --format sarif` emits SARIF 2.1.0 for GitHub code scanning and IDE ingestion
- **More export formats**: GraphML, collapsible tree HTML, community callflow HTML, and terse `file:line` query output
- **Manifest dependencies**: package manifests (Cargo.toml, go.mod, package.json, requirements.txt, …) become `depends_on` edges to external packages
- **Context benchmark**: `tracers bench` quantifies token savings of graph queries vs reading files
- **Cycle detection**: Identify dependency cycles in your codebase
- **Path analysis**: Find paths between symbols and understand relationships
- **Incremental caching**: Fast repeated scans with content-addressed caching
- **Deterministic output**: Reproducible results for identical source trees
- **Machine-readable export**: JSON output with schema validation
- **Graph validation**: `tracers validate` checks every edge references an existing node
- **Local analysis**: No cloud services or external APIs required

## Get Started

### From a release binary

Prebuilt binaries for Linux and macOS (x86_64 and aarch64) are attached to
GitHub releases:

```bash
curl -fsSL https://raw.githubusercontent.com/hieudoanm/tracers/main/scripts/install.sh | sh
```

The script detects your platform, downloads `tracers-<os>-<arch>`, and installs
it to `~/.local/bin`. To install from your local working tree instead:

```bash
./scripts/install-local.sh
```

### From source

```bash
# Clone the repository
git clone https://github.com/hieudoanm/tracers.git tracers
cd tracers

# Build with Cargo
cargo build --release

# The binary will be at target/release/tracers
```

### Requirements

- Rust 1.85 or later
- Cargo (comes with Rust)

## Usage

### Scan a repository

```bash
# Scan the current directory
tracers scan

# Scan and generate the interactive visual explorer (.tracers/graph.html)
tracers scan . --write-tracers-dir

# Scan a specific path
tracers scan /path/to/repository

# Write output to a file
tracers scan . -o graph.json

# Filter by language
tracers scan . --language typescript

# Exclude files matching a pattern
tracers scan . --exclude "node_modules/**"
```

### Query a graph

```bash
# Get statistics
tracers stats

# Find callers of a function
tracers callers myFunction

# Find callees of a function
tracers callees myFunction

# List references to a symbol
tracers refs MyClass

# Show dependencies
tracers deps src/main.ts

# Show transitive dependencies
tracers deps src/main.ts --transitive

# Impact analysis
tracers impact src/utils.ts

# Find a path between two symbols
tracers path mainFunction helperFunction

# Detect dependency cycles
tracers cycles

# Detect communities (clusters of connected symbols)
tracers communities

# List the most connected nodes (hubs)
tracers hubs

# Report coupling hotspots and file dependencies
tracers hotspots

# Explain a symbol: metadata, community, degree breakdown
tracers explain myFunction

# Report impact of files changed vs HEAD (git working tree)
tracers affected --base HEAD

# Generate a Markdown architecture report
tracers report -o REPORT.md

# Run architecture rules (CI gate: exit 2 on error findings)
tracers diagnose --fail-on warning

# Export a per-node Markdown wiki (or a docsify site with --docsify)
tracers wiki -o wiki --docsify

# Merge graphs from multiple repositories
tracers merge a.json b.json -o merged.json

# Serve a read-only HTTP query API on :8080
tracers serve --addr 127.0.0.1:8080

# Measure context-token savings of graph queries
tracers bench

# Watch a repo and report graph diffs as files change
tracers watch . --interval 2

# Diff two exported graphs (e.g. base vs head of a PR)
tracers diff base.json head.json

# Ingest a SCIP index (rust-analyzer scip, scip-typescript, …)
tracers ingest index.scip -o scip-graph.json

# Go-to-definition / find-references / sequence diagram
tracers definition myFunction
tracers references myFunction
tracers sequence main helper --max-depth 10

# Typed Mermaid diagrams (flowchart, class, pie, mindmap, layered, lifecycle, workflow)
tracers diagram flowchart Graph.stats -o flow.mmd
tracers diagram class Graph
tracers diagram layered -o layers.mmd

# Ingest docs (Markdown links + `Symbol` mentions) and merge with code graph
tracers docs docs/ --symbols .tracers/graph.json -o docs-graph.json
tracers merge .tracers/graph.json docs-graph.json -o merged.json

# Check configuration and parser availability
tracers check

# Validate graph integrity (every edge references an existing node)
tracers validate

# List supported languages
tracers languages
```

## Interactive Visual Graph Explorer

Tracers includes a built-in, standalone visual graph explorer inspired by Obsidian's graph view. It runs locally in any web browser without needing a backend server or node build step.

```bash
# Generate the explorer files in .tracers/
tracers scan . --write-tracers-dir

# Open the explorer in your browser (e.g. on macOS)
open .tracers/graph.html
# Or serve with any static web server (VS Code Live Server, python3 -m http.server, etc.)
```

### Explorer Features

- **Hardware-Accelerated Canvas (D3-force)**: Smooth 60 FPS rendering using HTML5 Canvas (`devicePixelRatio`-scaled) that easily handles thousands of nodes and edges without DOM bottlenecks.
- **Obsidian Aesthetic**: Dark `#0e0e12` theme with soft glowing nodes colored by symbol kind (Classes, Functions, Files, Modules, Interfaces, etc.).
- **Ego-Network Isolation**: Hovering or clicking any node focuses on its closed neighborhood, dimming unrelated nodes and edges to 8% opacity.
- **Degree-Based Scaling**: Automatically scales node radii by connectivity so architectural hubs stand out.
- **Live Search**: Instant substring search across symbol names and repository-relative file paths.
- **Filter Drawer**: Toggle visibility of specific node kinds (Classes, Functions, Methods, etc.) and edge types (Calls, Imports, Contains, Uses Type, etc.) with real-time count badges.
- **Physics Tuning**: Live sliders for _Node Size_, _Link Distance_, _Repulsion Force_, and _Center Gravity_.
- **Interactive Inspector**: Inspect symbol kind, file path, inbound/outbound degree counts, and click connected neighbors to smoothly pan across the codebase.
- **Resilient Rendering**: Automatically filters out missing or unresolved edge endpoints, preventing dangling edge crashes.

### Screenshots

All shots below are captured from a scan of the tracers repository itself (~8,100 nodes, ~27,000 edges, 420 communities) — regenerate with `assets/screenshots.sh`.

**Community colouring** — Louvain clusters tint nodes; the legend isolates a subsystem on click:

![Graph explorer coloured by community](assets/screenshots/viewer-communities.png)

**Isolated community** — clicking a legend entry dims everything outside the subsystem:

![Single community isolated](assets/screenshots/viewer-community-focus.png)

**Search** — instant substring matching across symbol names and file paths:

![Search highlighting in the graph](assets/screenshots/viewer-search.png)

**Node inspector** — click any node for kind, location, degree breakdown, and neighbours:

![Node inspector card](assets/screenshots/viewer-node.png)

**Default view** — nodes coloured by symbol kind with degree-scaled radii:

![Default graph overview](assets/screenshots/viewer-overview.png)

**Callflow map** — `tracers graph --format callflow` aggregates edges to community level:

![Community callflow map](assets/screenshots/viewer-callflow.png)

**Containment tree** — `tracers graph --format tree` shows the file→symbol hierarchy, collapsible and searchable:

![Containment tree view](assets/screenshots/viewer-tree.png)

### CLI output

The newer analysis commands, run against the same self-scan:

**Architecture report** — `tracers report` composes communities, hubs, hotspots, cycles and entry points into one Markdown document:

![tracers report output](assets/screenshots/cli-report.png)

**Findings engine** — `tracers diagnose` evaluates architecture rules; `--fail-on` turns it into a CI gate:

![tracers diagnose output](assets/screenshots/cli-diagnose.png)

**Context benchmark** — `tracers bench` quantifies token savings of graph queries vs reading files:

![tracers bench output](assets/screenshots/cli-bench.png)

**Terse queries** — `--terse` emits one `file:line` result per line for agent pipelines:

![tracers callers --terse output](assets/screenshots/cli-terse.png)

## CLI Reference

### Global Options

- `-v, --verbose`: Enable verbose logging
- `-q, --quiet`: Silence all non-error output
- `-h, --help`: Print help
- `-V, --version`: Print version

### Commands

#### `tracers scan [PATH]`

Analyse a repository and generate a graph.

**Options:**

- `-o, --output <PATH>`: Write output files (.json, .dot, .html) to PATH (file or directory) instead of stdout
- `--include <GLOB>`: Include only files matching this glob pattern (repeatable)
- `--exclude <GLOB>`: Exclude files matching this glob pattern (repeatable)
- `--language <LANGUAGE>`: Only analyse the given language(s)
- `--no-cache`: Disable the syntax cache
- `--jobs <N>`: Number of parallel jobs
- `--write-tracers-dir`: Write .tracers/ directory with graph.json, graph.dot, and graph.html (enabled by default)
- `--no-tracers-dir`: Disable writing the .tracers directory
- `--config <PATH>`: Path to a tracers.toml configuration file

#### `tracers graph [PATH]`

Load or construct a graph and provide filtered graph output.

**Options:**

- `--format <FORMAT>`: Output format: json or dot (default: `output.format` from tracers.toml, then json)
- `-o, --output <PATH>`: Write output to PATH instead of stdout
- `--language <LANGUAGE>`: Filter by language
- `--kind <KIND>`: Filter by node kind
- `--graph <PATH>`: Load the graph from an exported JSON file instead of rescanning, then apply filters and re-emit

#### `tracers callers <SYMBOL> [PATH]`

Display callers of a symbol.

**Options:**

- `--max-depth <N>`: Maximum traversal depth (default: 32)
- `--max-results <N>`: Maximum number of results (default: 1000)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers callees <SYMBOL> [PATH]`

Display callees of a symbol.

**Options:**

- `--max-depth <N>`: Maximum traversal depth (default: 32)
- `--max-results <N>`: Maximum number of results (default: 1000)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers refs <SYMBOL> [PATH]`

List references to a symbol.

**Options:**

- `--max-depth <N>`: Maximum traversal depth (default: 32)
- `--max-results <N>`: Maximum number of results (default: 1000)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers deps <TARGET> [PATH]`

Display direct or transitive dependencies of a target.

**Options:**

- `--transitive`: Follow transitive dependencies
- `--max-depth <N>`: Maximum traversal depth (default: 32)
- `--max-results <N>`: Maximum number of results (default: 1000)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers dependents <TARGET> [PATH]`

Display symbols and files that depend on a target (reverse dependency traversal over imports, `depends_on`, `uses_type`, `inherits` and `implements` edges).

**Options:**

- `--max-depth <N>`: Maximum traversal depth (default: 32)
- `--max-results <N>`: Maximum number of results (default: 1000)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers reach <SYMBOL> [PATH]`

List nodes reachable from a symbol through calls, references, imports and other dependency edges.

**Options:**

- `--max-depth <N>`: Maximum traversal depth (default: 32)
- `--max-results <N>`: Maximum number of results (default: 1000)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers impact <TARGET> [PATH]`

Display static impact analysis for a target.

**Options:**

- `--max-depth <N>`: Maximum traversal depth (default: 32)
- `--max-results <N>`: Maximum number of results (default: 1000)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers path <SOURCE> <TARGET> [PATH]`

Find a path between two symbols or nodes.

**Options:**

- `--max-depth <N>`: Maximum traversal depth (default: 32)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers roots [PATH]`

List callable symbols with no incoming `calls` edges (entry-point candidates). This is not a dead-code report: dynamic dispatch, reflection, exported entry points, tests and callbacks can all legitimately have no statically visible caller.

**Options:**

- `--max-results <N>`: Maximum number of results (default: 1000)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers cycles [PATH]`

Detect dependency cycles.

**Options:**

- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers communities [PATH]`

Detect communities: clusters of densely connected nodes via deterministic
Louvain-style detection over semantic edges. Exported graphs include the same
partition (`communities` array + `metadata.community` per node) and the HTML
explorer can colour by community.

**Options:**

- `--limit <N>`: Maximum communities to show (default: 20)
- `--min-size <N>`: Only show communities with at least N nodes (default: 1)
- `--graph <PATH>`: Load the graph from an exported JSON file instead of rescanning

#### `tracers hubs [PATH]`

List the most connected nodes (god nodes / hubs) ranked by total degree.

**Options:**

- `--limit <N>`: Maximum number of results (default: 20)
- `--graph <PATH>`: Load the graph from an exported JSON file instead of rescanning

#### `tracers hotspots [PATH]`

Report coupling hotspots: symbol fan-in/fan-out with line counts, cross-file
dependency pairs, and per-file fan-in/fan-out totals.

**Options:**

- `--limit <N>`: Maximum number of results per section (default: 20)
- `--graph <PATH>`: Load the graph from an exported JSON file instead of rescanning

#### `tracers explain <SYMBOL> [PATH]`

Explain one symbol: canonical ID, kind, qualified name, location, language,
visibility, signature, community membership, in/out edge counts by kind, and
sample callers/callees.

**Options:**

- `--graph <PATH>`: Load the graph from an exported JSON file instead of rescanning

#### `tracers affected [PATH]`

Report the static impact of files changed relative to a git ref. Compares the
working tree (staged, unstaged, untracked, renamed) against `--base` and lists
reverse dependents for each changed file present in the graph. `.tracers/` is
always excluded. Static reachability only — not a runtime breakage claim.

**Options:**

- `--base <REF>`: Git ref to compare against (default: `HEAD`)
- `--max-depth <N>`: Maximum traversal depth (default: 8)
- `--max-results <N>`: Maximum dependents shown per file (default: 10)
- `--graph <PATH>`: Load the graph from an exported JSON file instead of rescanning

#### `tracers stats [PATH]`

Report graph statistics, including resolution-status and framework breakdowns.

**Options:**

- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers diagnostics [PATH]`

List analysis diagnostics collected during the scan: parse errors, unresolved imports, ambiguous symbols, skipped files and similar findings, sorted by severity.

**Options:**

- `--max-results <N>`: Maximum number of results (default: 1000)
- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

#### `tracers languages`

Report supported languages and analysis capabilities.

#### `tracers frameworks [PATH]`

Report frameworks detected from manifests and source conventions.

**Options:**

- `--include <GLOB>` / `--exclude <GLOB>`: Filter discovered files (repeatable)
- `--language <LANGUAGE>`: Only analyse the given language(s)

#### `tracers check [PATH]`

Validate configuration, discovery, and parser availability. Reports file
counts (including gitignored and unsupported files), skip-reason breakdown,
cache status, detected languages, and configured external tools.

**Options:**

- `--include <GLOB>` / `--exclude <GLOB>`: Filter discovered files (repeatable)
- `--language <LANGUAGE>`: Only analyse the given language(s)

#### `tracers validate [PATH]`

Validate graph integrity: every edge must reference an existing node. Fails if any dangling edge targets are found.

**Options:**

- `--graph <PATH>`: Load the graph from an exported JSON file (e.g. `.tracers/graph.json`) instead of rescanning

## Architecture

Tracers is organized as a Rust workspace with the following crates:

- **tracers-core**: Core graph model, stable identities, graph validation, and query engine
- **tracers-parser**: Repository discovery and Tree-sitter syntax extraction across all 40 supported languages
- **tracers-analysis**: Symbol resolution (`resolve/`), graph construction (`graph/`), and incremental caching
- **tracers-export**: Deterministic JSON and DOT export with schema validation
- **tracers-cli**: Command-line interface (`cli/`) and embedded Obsidian-style D3 graph template

The core engine is independent of the visualization layer and does not execute or upload source code.

## Language Support

Tracers supports 40 languages. Analysis depth varies by adapter — run
`tracers languages` for the live capability matrix. Markdown is opt-in
(`--language markdown` or `languages = ["markdown"]`) so documentation is
not indexed by default.

### Full analysis (symbols, imports, calls, cross-file references)

| Language   | Extensions      |
| ---------- | --------------- |
| TypeScript | .ts, .mts, .cts |
| TSX        | .tsx            |
| JavaScript | .js, .mjs, .cjs |
| JSX        | .jsx            |
| Python     | .py, .pyi       |
| Go         | .go             |
| Rust       | .rs             |
| Kotlin     | .kt, .kts       |
| Swift      | .swift          |
| Java       | .java           |
| C#         | .cs             |
| PHP        | .php            |
| Ruby       | .rb             |

### Partial analysis

| Language | Extensions                       | Extracts                              |
| -------- | -------------------------------- | ------------------------------------- |
| C        | .c, .h                           | Symbols (functions, structs, enums)   |
| C++      | .cpp, .cc, .cxx, .hpp, .hh, .hxx | Symbols (functions, classes, structs) |
| Dart     | .dart                            | Symbols (functions, classes, mixins)  |
| Scala    | .scala, .sc                      | Symbols (functions, classes, traits)  |
| R        | .r, .rmd                         | Symbols (functions)                   |
| Markdown | .md, .markdown                   | Wiki-link and markdown-link imports   |

### Symbol extraction via the generic adapter

These languages extract symbols (functions, types, modules, properties)
through the shared heuristic adapter; imports and call edges are not yet
resolved for them:

| Language         | Extensions                  |
| ---------------- | --------------------------- |
| Lua              | .lua                        |
| Haskell          | .hs, .lhs                   |
| OCaml            | .ml, .mli                   |
| Elixir           | .ex, .exs                   |
| Julia            | .jl                         |
| PowerShell       | .ps1, .psm1, .psd1          |
| F#               | .fs, .fsx, .fsi             |
| Erlang           | .erl, .hrl                  |
| Pascal           | .pp, .pas, .dpr, .dpk, .lpr |
| Fortran          | .f, .f90, .f95, .f03, .f08  |
| Common Lisp      | .lisp, .cl, .lsp, .el       |
| Solidity         | .sol                        |
| VB.NET           | .vb                         |
| Nix              | .nix                        |
| Prisma           | .prisma                     |
| GraphQL          | .gql, .graphql              |
| Protocol Buffers | .proto                      |
| Razor            | .cshtml, .vbhtml, .razor    |

### Syntax tree only

These languages are parsed into syntax trees (and counted in diagnostics)
but their adapters do not yet extract symbols, imports, or calls:

| Language | Extensions |
| -------- | ---------- |
| Zig      | .zig       |
| MATLAB   | .m         |
| GDScript | .gd        |
| Bash     | .sh, .bash |

### Current Limitations

- **TypeScript**: Relative ES module imports are resolved. tsconfig path aliases are not applied. Method resolution uses lexical scope and simple local type inference.
- **Python**: Absolute and relative module imports are resolved against discovered files. Dynamic imports, monkey-patching, and decorator effects are not modelled.
- **Go**: Imports resolve through go.mod module paths and package directories. Interface method sets are reported syntactically; satisfaction is not type-checked.
- **Rust**: crate/self/super use paths and simple module files are resolved. Macro expansion and trait method resolution are not performed.
- **Kotlin**: Imports and same-package declarations are resolved. Overload selection and extension resolution are conservative.
- **Swift**: Files in the same Swift package/module root share a lexical scope. Protocol witness and dynamic dispatch resolution are not performed.
- **Java**: Imports and same-package declarations are resolved. Overloads and type erasure are handled conservatively.
- **C#**: Using directives and namespace scope are considered. Advanced generics and LINQ are not fully modelled.
- **PHP**: Use statements and namespaced declarations are resolved. Dynamic includes and magic methods are not modelled.
- **Ruby**: require/require_relative are tracked. Dynamic method definition and metaprogramming are not modelled.

## Configuration

Tracers supports an optional project-level configuration file `tracers.toml`.

### Example Configuration

```toml
[analysis]
# Maximum file size in bytes (default: 1048576)
max_file_size = 1048576

# Follow symbolic links (default: false)
follow_symlinks = false

# Include generated code (default: false)
include_generated = false

# Enabled languages (default: all)
languages = ["typescript", "python", "go", "rust", "kotlin", "swift"]

# Glob patterns limiting which files are discovered (default: none)
include = []
exclude = []

# Parallel parse jobs (default: number of CPUs; 1 forces sequential)
jobs = 4

# Semantic analysis mode (default: "off"; "auto" falls back to syntax analysis)
semantic = "off"

[cache]
# Enable caching (default: true)
enabled = true

# Cache directory (default: ".tracers/cache")
directory = ".tracers/cache"

# Evict cache entries older than this many days (default: 30; 0 disables pruning)
max_age_days = 30

[output]
# Default output format (default: "json")
format = "json"
```

### Configuration Priority

Command-line arguments override configuration file values, which override defaults.

## Graph Schema

Tracers outputs a versioned JSON graph schema containing:

- **Repository metadata**: ID, name, root path, file count, language count
- **Analysis metadata**: Format, cache status, semantic mode, enabled languages
- **Language information**: Supported languages and grammar versions
- **Nodes**: Source code entities (files, modules, classes, functions, etc.)
- **Edges**: Relationships between entities (contains, imports, calls, references, etc.)
- **Diagnostics**: Parse errors, unresolved imports, ambiguous symbols
- **Statistics**: Counts by node kind, edge kind, language, and resolution status

### Node Kinds

- `repository`, `file`, `module`, `package`, `namespace`
- `class`, `struct`, `interface`, `trait`, `enum`
- `function`, `method`, `constructor`
- `variable`, `constant`, `type`, `property`, `parameter`
- `external_symbol`, `unknown`

### Edge Kinds

- `contains`, `imports`, `exports`
- `calls`, `references`
- `inherits`, `implements`, `uses_type`
- `defines`, `overrides`, `depends_on`

### Resolution Status

- `resolved_internal`: Resolved to a symbol within the repository
- `resolved_external`: Resolved to an external dependency
- `unresolved`: Could not be resolved
- `ambiguous`: Multiple possible targets

### Identity Notes

- Unresolved references materialise as `unresolved:<language>:<name>`
  placeholder nodes so the graph stays target-complete; the language
  qualifier keeps same-named unresolved symbols in different languages
  distinct.
- External dependencies materialise as `external:<language>:<qualified>`
  nodes when `include_external` is enabled.
- Multiple call sites between the same pair of symbols are aggregated into
  a single edge whose `sites` array records every source location.

## Development

### Building

```bash
# Build the workspace
cargo build --workspace

# Build with optimizations
cargo build --release

# Run tests
cargo test --workspace

# Run formatting checks
cargo fmt --check

# Run linter
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

### Testing

```bash
# Run all tests
cargo test --workspace

# Run tests for a specific crate
cargo test -p tracers-core
cargo test -p tracers-parser
cargo test -p tracers-analysis
cargo test -p tracers-export
cargo test -p tracers-cli
```

### Running the CLI

```bash
# Build and run
cargo run -- scan /path/to/repo

# Or use the built binary
./target/debug/tracers scan /path/to/repo
```

## Contributing

Contributions are welcome! Please see [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

## Acknowledgments

Tracers uses:

- [tree-sitter](https://tree-sitter.github.io/) for incremental syntax parsing
- [petgraph](https://github.com/petgraph/petgraph) for graph algorithms
- [serde](https://serde.rs/) for serialization

## License

This project is licensed under the [MIT License](LICENSE).
