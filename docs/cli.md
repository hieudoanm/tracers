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
    tracers communities [PATH]
    tracers hubs [PATH]
    tracers hotspots [PATH]
    tracers explain <SYMBOL>
    tracers affected [PATH]
    tracers stats [PATH]
    tracers languages
    tracers check [PATH]
    tracers validate [PATH]
    tracers report [PATH]
    tracers wiki [PATH]
    tracers merge <GRAPH.json>...
    tracers diagnose [PATH]
    tracers serve [PATH]
    tracers bench [SYMBOL]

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

### `tracers communities`

Detect communities: clusters of densely connected nodes computed with a
deterministic Louvain-style local-moving pass over semantic edges
(calls, references, type uses, inheritance, imports, dependencies). Each
community is labelled after its highest-degree member when one exists, and
smaller communities fall back to a directory label. Exported graphs carry the
same partition in the top-level `communities` array plus a
`metadata.community` key on each member node.

Supports `--limit` (default 20) and `--min-size`.

### `tracers hubs`

List the most connected nodes (god nodes / hubs), ranked by total degree over
impact-relevant edges.

### `tracers hotspots`

Report coupling hotspots: symbol fan-in/fan-out with source line counts,
cross-file dependency pairs, and per-file fan-in/fan-out totals.

### `tracers explain <SYMBOL>`

Explain one symbol: canonical ID, kind, qualified name, location, language,
visibility, signature, community membership, in/out edge counts by kind, and
sample callers/callees.

### `tracers affected`

Report the static impact of files changed relative to a git ref (`--base`,
default `HEAD`, compared against the working tree including staged, unstaged,
untracked and renamed files). For each changed file that exists in the graph,
it lists reverse dependents; changed files with no graph node are reported
explicitly. `.tracers/` output is always excluded. This is static
reachability, not a runtime breakage claim.

Supports `--graph`, `--max-depth` (default 8) and `--max-results` (dependents
shown per file, default 10).

### `tracers stats`

Report counts for files, languages, symbols, edges, relationship types, unresolved references, and analysis diagnostics.

### `tracers languages`

Report supported languages, detected parser versions, and available semantic-analysis capabilities.

### `tracers check`

Validate configuration, source discovery, parser availability, and optional semantic-analysis tools without performing unnecessary work.

### `tracers validate`

Validate graph integrity: every edge must reference an existing node. Fails if any dangling edge targets are found.

### `tracers report`

Generate a Markdown architecture report (GRAPH_REPORT style): repository stats,
languages, frameworks, edge-kind breakdown, communities with labels and top
members, god nodes, symbol hotspots, file coupling, dependency cycles,
entry-point candidates, and diagnostics. Supports `--graph`, `-o/--output`.

### `tracers wiki`

Export an Obsidian-style wiki: `index.md` plus one Markdown page per node
under `nodes/`, with `[[wikilinks]]` for every graph relationship and a
"Referenced by" backlink section. Page names derive deterministically from
node names plus a stable hash of the canonical ID. Writes to `--output`
(default `wiki/`).

### `tracers merge`

Merge two or more exported `graph.json` documents into a single graph.
Each input is namespaced by repository name so identical relative paths in
different repositories do not collide (`file:repo-a/src/x.py`). Edges that
were `unresolved` in a single-repo scan get a second-chance resolution pass:
an unambiguous name match in the merged symbol table retargets the edge and
marks it `resolved_internal`/`heuristic`. Prints merge counters on stderr;
`-o/--output` writes the merged document.

### `tracers diagnose`

Evaluate architecture rules over the graph and report findings. Rules:
`dependency_cycle` (SCCs over dependency edges), `import_cycle` (SCCs over
import/dependency edges only), `hub` (connectivity ≥ 30), `concentration`
(≥ 50% of semantic edges through top hubs), `internal_leak` (community with
cross-community edges but no internal ones), `complexity` (symbol > 200
lines), `unresolved`/`unresolved_call`, `duplicate` (identical signatures in
multiple files). Supports `--min-severity`, `--fail-on <severity>` (exit 2 —
the CI gate), `--format text|json`, `--limit`, `--graph`.

### `tracers serve`

Serve the graph over a read-only HTTP/1.1 JSON API (hand-rolled transport,
no runtime deps). Loads the graph once at startup. Endpoints: `GET /health`,
`/stats`, `/node?selector=`, `/neighbors?kind=callers|callees|refs|dependents|reach&symbol=`,
`/deps?target=&transitive=1`, `/impact?target=`, `/path?source=&target=`,
`/communities`, `/hubs`, `/findings?min=`, `/graph`. Options: `--addr`
(default `127.0.0.1:8080`), `--token` (Bearer auth).

### `tracers bench`

Estimate context savings: for a workload of `callers`/`callees`/`deps`/`impact`
queries (a given symbol, or the top hubs by default), compare the bytes of
distinct result source files an agent would have to read versus the bytes of
compact JSON query results. Prints per-query and total ratios. Files missing
on disk are reported, never silently counted.

### Query output modes

`callers`, `callees`, `refs`, `deps`, `impact`, `dependents`, `reach`, `roots`
and `affected` accept `--graph` to run against an exported document. The
neighbor-listing commands (`callers`, `callees`, `refs`, `deps`, `impact`,
`dependents`, `reach`, `roots`) also accept `--terse`: one `file:line`-style
result per line (`location⇥name⇥kind⇥edge_kind`) for agent/pipeline use.

### `tracers graph --format`

Beyond `json` and `dot`, `tracers graph` supports:

- `graphml` — GraphML 1.0 for Gephi/yEd/Cytoscape
- `tree` — standalone collapsible containment-tree HTML (D3)
- `callflow` — community-aggregated call-flow HTML map
- `html` — the embedded D3 force-graph explorer (same as `scan` output)
- `report` — the Markdown report from `tracers report`

### Manifest dependency edges

`scan`/`graph` parse package manifests (Cargo.toml, go.mod, package.json,
composer.json, requirements*.txt, pyproject.toml, Gemfile, pom.xml,
build.gradle(.kts), Package.swift, build.sbt, Podfile, Cartfile, *.csproj,
pubspec.yaml) and emit `package:<dir> --depends_on--> external:<lang>:<dep>`
edges with `resolved_external` status for every declared third-party
dependency. Package nodes are shared with the existing package model; deps
are recorded under their declared coordinates (no alias expansion).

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
- Optional detected communities (node membership via `metadata.community`).

Use repository-relative paths.

Represent optional data explicitly and document whether omitted fields, null values, or empty arrays are used.

Add a JSON Schema file and validate exported graphs in automated tests.

Provide a compatibility policy for schema changes.

Ensure that output ordering is deterministic. Sort nodes and edges by stable identifiers and relationship types, and sort source locations where necessary.

Do not include timestamps, absolute paths, machine-specific details, or nondeterministic iteration order in canonical output unless explicitly requested.
