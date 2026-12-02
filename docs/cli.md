# Tracers — CLI & Graph Format

Extracted from `AGENTS.md`.

---

## 7. CLI Specification

Create a CLI named `tracers`.

Implement the following command structure:

    tracers scan [PATH]
    tracers graph [PATH]
    tracers callers <SYMBOL>
    tracers callees <SYMBOL>
    tracers refs <SYMBOL>
    tracers deps <TARGET>
    tracers impact <TARGET>
    tracers path <SOURCE> <TARGET>
    tracers cycles [PATH]
    tracers stats [PATH]
    tracers languages
    tracers check [PATH]
    tracers validate [PATH]

Exact syntax can be adjusted to avoid ambiguity, but equivalent functionality must exist.

### `tracers scan`

Analyse a repository and generate a graph.

Support options such as:

- `--format json` (output format for stdout: json or dot)
- `--output PATH` (write output files `.json`, `.dot`, and `.html` to file or directory)
- `--include GLOB`
- `--exclude GLOB`
- `--language LANGUAGE`
- `--no-cache`
- `--jobs N`
- `--verbose`
- `--quiet`
- `--config PATH`
- `--write-tracers-dir` (generate `.tracers/graph.json`, `.tracers/graph.dot`, and `.tracers/graph.html`; enabled by default)
- `--no-tracers-dir` (disable writing the `.tracers` directory)

Default to a useful, predictable output format. Do not flood standard output with progress messages when JSON is being written to standard output.

### `tracers graph`

Load or construct a graph and provide filtered graph output.

### `tracers callers` and `tracers callees`

Display relationships with source locations and resolution status.

Support depth and result limits.

### `tracers refs`

List references to a symbol.

### `tracers deps`

Display direct or transitive dependencies.

### `tracers impact`

Display affected nodes and the dependency or call paths explaining their inclusion.

### `tracers path`

Find a path between two symbols or graph nodes.

Clearly report when no path exists or when the query is ambiguous.

### `tracers cycles`

Detect dependency cycles and report the involved nodes.

### `tracers stats`

Report counts for files, languages, symbols, edges, relationship types, unresolved references, and analysis diagnostics.

### `tracers languages`

Report supported languages, detected parser versions, and available semantic-analysis capabilities.

### `tracers check`

Validate configuration, source discovery, parser availability, and optional semantic-analysis tools without performing unnecessary work.

### `tracers validate`

Validate graph integrity: every edge must reference an existing node. Fails if any dangling edge targets are found.

Implement useful `--help` output, meaningful exit codes, and actionable error messages for every command.

## 8. JSON Graph Format

Define a versioned JSON graph schema.

Include:

- Schema version.
- Tracers version.
- Repository metadata.
- Analysis configuration metadata.
- Supported language and analyzer information.
- Nodes.
- Edges.
- Source locations.
- Diagnostics.
- Resolution status.
- Optional analysis statistics.

Use repository-relative paths.

Represent optional data explicitly and document whether omitted fields, null values, or empty arrays are used.

Add a JSON Schema file and validate exported graphs in automated tests.

Provide a compatibility policy for schema changes.

Ensure that output ordering is deterministic. Sort nodes and edges by stable identifiers and relationship types, and sort source locations where necessary.

Do not include timestamps, absolute paths, machine-specific details, or nondeterministic iteration order in canonical output unless explicitly requested.
