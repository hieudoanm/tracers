# Tracers — Documentation, CI & Milestones

Extracted from `AGENTS.md`.

---

## 13. Documentation and Developer Experience

Create:

- A comprehensive README.
- Installation and build instructions.
- Quick-start examples.
- CLI reference.
- Architecture overview.
- Language support matrix.
- Graph schema documentation.
- Analysis limitations.
- Configuration reference.
- Development and testing instructions.
- Contribution guidelines.
- Troubleshooting guide.
- Performance benchmarking instructions.

The README must explain the difference between syntax-level relationships and semantically resolved relationships.

Provide realistic example output from actual fixtures.

Do not claim a feature is supported until it is implemented and tested.

## 14. Continuous Integration and Release

Set up CI to:

- Build the Rust workspace.
- Run formatting checks.
- Run Clippy.
- Run unit and integration tests.
- Validate JSON schemas.
- Test supported operating systems where practical.
- Build release binaries for supported targets.

Prioritise macOS on Apple Silicon and common Linux environments, while keeping the implementation portable.

Add Windows support when dependencies and external tool integrations permit it.

Pin toolchain and dependency versions appropriately. Avoid unnecessary nightly Rust features.

Provide a reproducible release process and useful version output.

## 15. Implementation Milestones

Implement in the following order.

### Milestone 1: Working Rust foundation

- Initialise the project.
- Establish the module architecture.
- Implement the CLI.
- Implement repository discovery.
- Define graph nodes, edges, IDs, and source locations.
- Implement JSON export.
- Add unit tests and CI.

Deliverable: Tracers scans a repository and emits a valid, deterministic graph containing files.

### Milestone 2: Syntax extraction across all fifteen languages

- Integrate Tree-sitter grammars.
- Implement language detection.
- Extract declarations, imports, and call expressions.
- Record syntax-level relationships and diagnostics.
- Add realistic fixtures for all languages.

Deliverable: Tracers produces useful syntax-level graphs for TypeScript, Python, Go, Rust, Kotlin, Swift, Java, C#, PHP, Ruby, C, C++, Dart, Scala, and R.

### Milestone 3: Dependency analysis

- Resolve straightforward relative imports.
- Analyse modules and packages.
- Add dependency traversal and cycle detection.
- Implement graph statistics and query APIs.

Deliverable: Tracers can answer basic repository dependency questions.

### Milestone 4: Semantic analysis

- Integrate TypeScript Compiler API.
- Integrate Go type information.
- Improve Python symbol and import resolution.
- Improve Rust resolution using suitable compiler or IDE tooling.
- Investigate Kotlin and Swift semantic integrations.
- Add explicit resolution status and confidence metadata.

Deliverable: Tracers resolves a documented subset of cross-file calls and references accurately for each language.

### Milestone 5: Call graphs and impact analysis

- Implement callers and callees.
- Add call-site metadata.
- Implement graph paths and reachability.
- Implement reverse dependencies and impact analysis.
- Add ambiguity and unresolved-call handling.

Deliverable: Developers can investigate call chains and potential change impact from the CLI.

### Milestone 6: Incremental analysis

- Implement content hashing.
- Cache syntax extraction.
- Add semantic cache invalidation.
- Compare cached results against clean scans.
- Benchmark representative repositories.

Deliverable: Repeated scans avoid unnecessary work while preserving correctness.

### Milestone 7: Visualisation and release readiness

- Finalise the graph schema.
- Implement the standalone Obsidian-style visual graph explorer using D3.js and HTML5 Canvas (`graph_template.html`).
- Add interactive navigation, ego-network highlighting, search, and filtering.
- Implement graph validation (`tracers validate`) to enforce edge-node referential integrity.
- Improve packaging and release automation.
- Complete documentation and performance testing.

Deliverable: Tracers is usable as a high-performance CLI with full query capabilities and an integrated, standalone visual code-graph explorer.

## 16. Acceptance Criteria

The project is not complete merely because it compiles.

The implementation must satisfy these criteria:

1. Tracers builds successfully using the documented stable Rust toolchain.
2. A user can scan a repository without a mandatory external service.
3. All supported languages have functioning syntax adapters (primary adapters plus the generic tree-sitter adapter).
4. Supported declarations, imports, and call expressions are represented in the common graph.
5. Cross-file dependencies are resolved where the implementation has sufficient information.
6. Semantic-analysis coverage and limitations are reported honestly.
7. Callers, callees, dependency, path, cycle, and impact queries work on tested fixtures.
8. Exported JSON conforms to the documented schema.
9. Repeated scans produce deterministic canonical output.
10. Malformed files and missing optional tooling produce useful diagnostics.
11. Tests cover each language and the core graph algorithms.
12. Formatting, linting, tests, and CI pass.
13. Documentation reflects actual behaviour.
14. The core engine does not execute repository code or upload source files.
15. No major feature is represented by a placeholder or fabricated result.
