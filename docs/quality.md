# Tracers — Performance, Testing, Security & Configuration

Extracted from `AGENTS.md`.

---

## 9. Performance Requirements

Build for real-world repositories rather than synthetic demonstrations alone.

Priorities:

- Avoid reading the same file repeatedly during a scan.
- Parse independent files concurrently.
- Avoid unnecessary allocations in hot paths.
- Index nodes by ID, qualified name, and other useful lookup keys.
- Avoid repeatedly resolving the same symbol.
- Cache expensive analysis results safely.
- Bound memory growth for very large repositories.
- Provide progress reporting for long-running scans.
- Measure performance before implementing low-level optimisations.
- Keep deterministic output despite parallel execution.

Create benchmark fixtures at multiple repository sizes.

Measure:

- File discovery time.
- Parsing throughput.
- Symbol extraction time.
- Resolution time.
- Graph construction time.
- Query latency.
- Peak memory usage.
- Cache-hit performance.

Do not promise specific speedups without benchmark evidence.

## 10. Testing Strategy

Create meaningful automated tests for the engine and every language adapter.

### Unit tests

Test:

- Stable ID generation.
- Node and edge construction.
- Graph indexing.
- Graph validation.
- Relationship resolution.
- Graph traversal.
- Dependency cycles.
- Path queries.
- Impact analysis.
- Serialization and schema compatibility.
- Configuration parsing.
- Cache invalidation.

### Language fixtures

For each of the ten languages, create small realistic projects containing:

- Multiple files.
- Cross-file imports.
- Several functions and classes.
- Nested declarations where relevant.
- Direct function calls.
- Method calls.
- Type references.
- Inheritance or interface implementation where applicable.
- Unresolved symbols.
- Syntax errors.
- Overloaded functions or methods where supported.
- External dependencies.
- Edge cases specific to the language.

Each fixture must have expected graph results or explicit assertions.

Do not use snapshots as the only test of semantic correctness.

### Integration tests

Verify:

- The CLI works from a clean build.
- Scanning a repository generates valid JSON.
- The same repository produces deterministic output.
- Query commands return correct results.
- Partial failures produce useful diagnostics.
- Cache-enabled and cache-disabled results match.
- Missing optional tooling does not break syntax-only analysis.
- Exclusion patterns are respected.
- Large fixtures complete within reasonable test budgets.

### Quality checks

Run and fix failures from:

- `cargo fmt --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo test --workspace`
- Documentation tests.
- JSON Schema validation.
- Frontend checks if the frontend has been implemented.

Use additional checks only when their maintenance cost is justified.

## 11. Security and Reliability

Treat repositories as untrusted input.

- Never execute scanned source code.
- Do not automatically install project dependencies.
- Do not execute arbitrary project build scripts.
- Avoid shell interpolation when invoking external tools.
- Use explicit executable paths and argument arrays.
- Apply timeouts to external analyzers.
- Limit diagnostic output and protect against oversized files.
- Handle symlinks and path traversal carefully.
- Do not upload repository content.
- Avoid logging secrets or source-code contents unnecessarily.
- Validate configuration and imported graph data.
- Handle malformed files without panicking.
- Prevent one malformed file from corrupting unrelated graph results.

Any optional semantic-analysis helper must follow the same security constraints.

## 12. Configuration

Support an optional project-level configuration file, for example `tracers.toml`.

Allow configuration of:

- Included and excluded paths.
- Enabled languages.
- Analysis depth or scope where relevant.
- Semantic-analysis modes.
- External tool paths.
- Cache location and behaviour.
- Parallelism.
- Output format.
- Diagnostic verbosity.
- Generated-code handling.

Provide documented defaults.

Command-line arguments should override configuration values predictably.

Do not require a configuration file for a basic scan.
