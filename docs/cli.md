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

**Graph cache:** query commands (`callers`, `diagram`, `impact`, `stats`,
…) reuse a cached graph document under `.tracers/cache/graph/` when the
discovered file set, contents, and graph-affecting config are unchanged —
repeat queries skip the full rescan. `tracers scan` seeds the same cache.
Any source or config change misses cleanly; `--no-cache` on `scan` also
skips seeding it.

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

Generate an architecture report. `--format markdown` (default) produces a
GRAPH_REPORT-style Markdown document: repository stats, languages, frameworks,
edge-kind breakdown, communities with labels and top members, god nodes,
symbol hotspots, file coupling, dependency cycles, entry-point candidates,
and diagnostics. `--format card` produces a self-contained HTML "share card"
— stats tiles, top communities, hotspots, and a findings severity summary in
a single screenshot-friendly page. Supports `--graph`, `-o/--output`.

### `tracers wiki`

Export a per-node Markdown wiki: `index.md` plus one page per node under
`nodes/`, with standard Markdown links for every graph relationship and a
"Referenced by" backlink section (links render in both Obsidian and
docsify). Page names derive deterministically from node names plus a stable
hash of the canonical ID. Writes to `--output` (default `wiki/`).
`--docsify` additionally emits `index.html` (docsify bootstrap) and
`_sidebar.md` (community-grouped navigation), producing a publishable
GitHub Pages site.

### `tracers merge`

Merge two or more exported `graph.json` documents into a single graph.
Each input is namespaced by repository name so identical relative paths in
different repositories do not collide (`file:repo-a/src/x.py`). Edges that
were `unresolved` in a single-repo scan get a second-chance resolution pass:
an unambiguous name match in the merged symbol table retargets the edge and
marks it `resolved_internal`/`heuristic`. A second type-aware pass then
disambiguates same-named symbols: the caller's enclosing type
(`uses_type`/`inherits`/`implements` anchors, qualified-name owner, and
repo slug) picks the candidate under the matching type, so `Util.save`
cross-repo calls resolve to the caller's own `Util` rather than staying
ambiguous. Prints merge counters on stderr; `-o/--output` writes the
merged document.

### `tracers diagnose`

Evaluate architecture rules over the graph and report findings. Rules:
`dependency_cycle` (SCCs over dependency edges), `import_cycle` (SCCs over
import/dependency edges only), `hub` (connectivity ≥ 30), `concentration`
(≥ 50% of semantic edges through top hubs), `internal_leak` (community with
cross-community edges but no internal ones), `complexity` (cyclomatic
complexity from AST branch/loop/boolean-operator counts, > 10),
`layer_violation` (semantic edge from a more-core to a more-outer declared
layer, via `--layers name=prefix,...` ordered core→outer),
`unresolved`/`unresolved_call`, `duplicate` (identical signatures in
multiple files). Supports `--min-severity`, `--fail-on <severity>` (exit 2 —
the CI gate), `--format text|json|sarif` (SARIF 2.1.0 for code scanning),
`--limit`, `--graph`, `--layers`.

### `tracers unresolved`

Triage unresolved edges: totals by edge kind, target language prefix
(`unresolved:<lang>:<name>`), source language, and the top unresolved target
names — each annotated with `<- external_symbol indexed` when the name
matches an ingested external-symbol index (SCIP). Use it to quantify how
much of the unresolved volume is genuine externals versus fixable
resolution gaps. Supports `--graph`.

### `tracers pr`

PR-review report composing `affected` + `diagnose`: diffs the working tree
against a base git ref (`--base`, default `HEAD`), reports changed files,
impacted symbols, and findings scoped to the change set. Supports `--graph`,
`--max-depth`, `--fail-on <severity>` (exit 2 — the CI gate), and `--json`.

### `tracers serve`

Serve the graph over a read-only HTTP/1.1 JSON API (hand-rolled transport,
no runtime deps). Loads the graph once at startup. Endpoints: `GET /health`,
`/stats`, `/node?selector=`, `/neighbors?kind=callers|callees|refs|dependents|reach&symbol=`,
`/deps?target=&transitive=1`, `/impact?target=`, `/path?source=&target=`,
`/communities`, `/hubs`, `/findings?min=`, `/graph`. Options: `--addr`
(default `127.0.0.1:8080`), `--token` (Bearer auth), `--query-log PATH`
(append JSONL query telemetry; also `TRACERS_QUERY_LOG`).

### `tracers mcp`

Run an MCP server over stdio (default) or streamable-HTTP (`--http ADDR`).
Tools mirror the CLI: `stats`, `cycles`, `validate`, `frameworks`,
`communities`, `hubs`, `hotspots`, `explain`, `diagnose`, `report`,
`affected`, `callers`, `callees`, `refs`, `deps`, `impact`, `dependents`,
`reach`, `path`, `roots`, `languages`, `graph_export`. `--token` requires
Bearer auth on HTTP; `--query-log PATH` (or `TRACERS_QUERY_LOG`) appends a
JSONL record per tool call.

The server also exposes MCP **resources** — `tracers://report`,
`tracers://stats`, `tracers://communities`, `tracers://hotspots`,
`tracers://hubs`, `tracers://cycles`, `tracers://languages` — and **prompts**
— `review-impact`, `explain-symbol`, `architecture-overview` — for clients
that consume resources/prompts rather than tools.

### `tracers definition <SYMBOL>` / `tracers references <SYMBOL>`

LSP-style queries: `definition` prints the resolved node's kind, location
(`file:line:col`), signature, parent and metadata; `references` lists every
incoming edge (grouped by edge kind with resolution status), `--terse` for
`file:line` output.

### `tracers sequence <SOURCE> <TARGET>`

Render the call path between two symbols as a Mermaid `sequenceDiagram`
(participants = path nodes, arrows labelled by edge kind). `-o/--output`
writes to a file.

### `tracers watch`

Poll the repository (`--interval` seconds, default 2) and rebuild the graph
when discovered files change (content-addressed syntax cache keeps rebuilds
fast). Each change prints the file delta plus node/edge counts added and
removed. Accepts the usual `--include/--exclude/--language/--no-cache/
--jobs/--config` scan flags.

### `tracers diff <BEFORE.json> <AFTER.json>`

Diff two exported graph documents: node/edge counts and kind breakdowns,
added/removed nodes and edges, per-node degree changes, and dependency-cycle
delta ("did this PR add a cycle?"). `--json` for machine-readable output.
Typical PR flow: `tracers scan . -o base.json` on the base ref, rescan, then
`tracers diff base.json head.json`.

### `tracers ingest <INDEX.scip>`

Convert a SCIP index (emitted by `rust-analyzer scip`, `scip-typescript`,
`scip-java`, etc.) into a tracers graph JSON document. A minimal protobuf
decoder is built in — no external indexer dependency. Definition occurrences
become symbol nodes with source ranges; other occurrences become
`references`/`imports` edges attributed to the nearest enclosing definition
(`ResolutionOrigin::Compiler`); symbols not defined in the index become
`external_symbol` nodes. Pipe the output into `tracers merge` to join it
with a repository scan. LSIF is not supported — re-index with SCIP.

### `tracers diagram <KIND> [SYMBOL]`

Render a typed Mermaid diagram over the code graph. KIND is one of:

- `flowchart` — community-grouped overview of the highest-degree symbols;
  pass a SYMBOL to scope to its 2-hop neighborhood instead.
- `class` — `classDiagram` of a type's direct members and heritage
  relations; the selector may be the type itself or any member
  (`diagram class Graph.stats` renders `Graph`).
- `pie` — node counts by kind.
- `mindmap` — repository → top communities → contributing files.
- `layered` — communities as ranked subgraphs ordered by their
  inter-community dependency direction (topological, barycenter-ordered).
- `dataflow` — HTML-only: force layout with edges drawn as directional
  flows between symbol communities.
- `radial` — HTML-only: ego-network radial layout around the highest-degree
  symbol (or the given SYMBOL selector).
- `lifecycle` — `stateDiagram-v2` of a symbol's neighbourhood: symbols as
  states, semantic edges as transitions (accepts an optional SYMBOL scope).
- `workflow` — `flowchart LR` pipeline: communities as numbered stages in
  dependency order with inter-stage flow edges.
- `sequence` — `sequenceDiagram` of the longest call path from a source
  (the SYMBOL selector, or the highest-out-degree symbol unscoped).
- `architecture` — `flowchart LR` bands: top-level directory groups as
  swimlanes with member symbols gridded inside.

`-o/--output` writes to a file; `--max-nodes` caps rendered nodes.
`--format` selects the renderer:

- `mermaid` (default) — text output; `dataflow`/`radial` are rejected.
- `html` — self-contained interactive page: all eleven diagram kinds are
  available as tabs over the same embedded graph, with zoom/pan, symbol
  filtering, hover inspection, and one-click SVG/PNG export. KIND selects
  the initial tab (default `flowchart`).
- `svg` — server-side SVG render of the layered community layout (KIND is
  ignored; Mermaid kinds only).

### `tracers docs <DIR> [--symbols graph.json]`

Ingest non-code documents into a graph JSON document. Every
`.md`/`.markdown`/`.txt`/`.rst`/`.adoc`/`.asciidoc`/`.org`/`.ipynb`/`.yaml`/`.yml`
file under DIR becomes a `document` node (named after its first heading —
`#` for Markdown, `= ` for org, the notebook filename for `.ipynb`, whose
markdown cells are concatenated and whose code cells contribute `#`
comments). Markdown/Asciidoc/org links, `[[wiki]]` links, and YAML/config
file references (`extends:`, `source:`) that resolve inside the scanned
tree become `references` edges. `.sql` files are also picked up: `CREATE TABLE` statements become
`struct` nodes, `CREATE TYPE ... AS ENUM` become `enum` nodes, foreign-key
constraints become `references` edges, and column types referencing other
tables become `uses_type` edges. With `--symbols` pointing at an exported
code `graph.json`, backtick-quoted mentions (`` `Graph.stats` ``,
`` `add_node` ``) become `references` edges to matching code symbols —
resolved by qualified name, then unique name; unmatched or ambiguous
mentions get explicit `unresolved:markdown:<name>` placeholders. Merge the
output with a code scan via `tracers merge`.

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
