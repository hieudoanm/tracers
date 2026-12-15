//! CLI command definitions.

use std::path::PathBuf;

use clap::Subcommand;

/// CLI subcommands.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Analyse a repository and generate a graph.
    Scan {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Write output to PATH instead of stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,

        /// Include only files matching this glob pattern (repeatable).
        #[arg(long)]
        include: Vec<String>,

        /// Exclude files matching this glob pattern (repeatable).
        #[arg(long)]
        exclude: Vec<String>,

        /// Only analyse the given language(s).
        #[arg(long)]
        language: Option<String>,

        /// Disable the syntax cache.
        #[arg(long)]
        no_cache: bool,

        /// Number of parallel jobs.
        #[arg(long)]
        jobs: Option<usize>,

        /// Path to a tracers.toml configuration file.
        #[arg(long)]
        config: Option<PathBuf>,

        /// Write .tracers/ directory with graph.json, graph.dot, and graph.html (enabled by default).
        #[arg(long, action = clap::ArgAction::SetTrue, default_value_t = true, overrides_with = "no_tracers_dir")]
        write_tracers_dir: bool,

        /// Disable writing the .tracers directory.
        #[arg(long, overrides_with = "write_tracers_dir")]
        no_tracers_dir: bool,
    },
    /// Load or construct a graph and provide filtered graph output.
    Graph {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Output format: json or dot (defaults to tracers.toml output.format, then json).
        #[arg(short = 'f', long)]
        format: Option<String>,

        /// Write output to PATH instead of stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,

        /// Filter by language.
        #[arg(long)]
        language: Option<String>,

        /// Filter by node kind (comma-separated for multiple).
        #[arg(long)]
        kind: Option<String>,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,
    },
    /// Display callers of a symbol.
    Callers {
        /// Symbol selector (ID, qualified name, or short name).
        symbol: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum traversal depth.
        #[arg(long, default_value = "32")]
        max_depth: usize,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Emit one `file:line` result per line (agent-friendly).
        #[arg(long)]
        terse: bool,
    },
    /// Display callees of a symbol.
    Callees {
        /// Symbol selector (ID, qualified name, or short name).
        symbol: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum traversal depth.
        #[arg(long, default_value = "32")]
        max_depth: usize,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Emit one `file:line` result per line (agent-friendly).
        #[arg(long)]
        terse: bool,
    },
    /// List references to a symbol.
    Refs {
        /// Symbol selector (ID, qualified name, or short name).
        symbol: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum traversal depth.
        #[arg(long, default_value = "32")]
        max_depth: usize,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Emit one `file:line` result per line (agent-friendly).
        #[arg(long)]
        terse: bool,
    },
    /// Display dependencies of a target.
    Deps {
        /// Target symbol or file.
        target: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Include transitive dependencies.
        #[arg(long)]
        transitive: bool,

        /// Maximum traversal depth.
        #[arg(long, default_value = "32")]
        max_depth: usize,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Emit one `file:line` result per line (agent-friendly).
        #[arg(long)]
        terse: bool,
    },
    /// Display impact analysis for a target.
    Impact {
        /// Target symbol or file.
        target: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum traversal depth.
        #[arg(long, default_value = "32")]
        max_depth: usize,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Emit one `file:line` result per line (agent-friendly).
        #[arg(long)]
        terse: bool,
    },
    /// Display symbols and files that depend on a target (reverse dependencies).
    Dependents {
        /// Target symbol or file.
        target: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum traversal depth.
        #[arg(long, default_value = "32")]
        max_depth: usize,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Emit one `file:line` result per line (agent-friendly).
        #[arg(long)]
        terse: bool,
    },
    /// List nodes reachable from a symbol through calls, references and dependencies.
    Reach {
        /// Symbol selector (ID, qualified name, or short name).
        symbol: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum traversal depth.
        #[arg(long, default_value = "32")]
        max_depth: usize,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Emit one `file:line` result per line (agent-friendly).
        #[arg(long)]
        terse: bool,
    },
    /// List analysis diagnostics (parse errors, unresolved imports, skipped files).
    Diagnostics {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,
    },
    /// Find a path between two symbols.
    Path {
        /// Source symbol.
        source: String,

        /// Target symbol.
        target: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum traversal depth.
        #[arg(long, default_value = "32")]
        max_depth: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,
    },
    /// Show the definition location and metadata of a symbol.
    Definition {
        /// Symbol selector (ID, qualified name, or short name).
        symbol: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,
    },
    /// List all incoming references (usages) of a symbol.
    References {
        /// Symbol selector (ID, qualified name, or short name).
        symbol: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Emit one `file:line` result per line (agent-friendly).
        #[arg(long)]
        terse: bool,
    },
    /// Render a call path between two symbols as a Mermaid sequence diagram.
    Sequence {
        /// Source symbol.
        source: String,

        /// Target symbol.
        target: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum traversal depth.
        #[arg(long, default_value = "32")]
        max_depth: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Write the diagram to PATH instead of stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
    },
    /// Render a typed diagram over the code graph — Mermaid text by
    /// default, or a self-contained interactive HTML page with
    /// `--format html`.
    ///
    /// KIND is one of: `flowchart` (community-grouped overview, or a
    /// symbol's neighborhood when SYMBOL is given), `class` (type members
    /// and heritage for a type selector), `pie` (node counts by kind),
    /// `mindmap` (repository → communities → files), `layered` (communities
    /// ordered by their dependency direction).
    Diagram {
        /// Diagram kind: flowchart, class, pie, mindmap, layered, dataflow,
        /// radial, lifecycle, workflow, sequence, or architecture
        /// (dataflow/radial require --format html).
        kind: String,

        /// Optional symbol/type selector scoping flowchart, pie, mindmap,
        /// lifecycle, sequence, architecture, or required by class.
        symbol: Option<String>,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Maximum rendered nodes.
        #[arg(long, default_value = "200")]
        max_nodes: usize,

        /// Output format: `mermaid` (text) or `html` (interactive page with
        /// all diagram kinds, zoom, and SVG/PNG export).
        #[arg(long, default_value = "mermaid")]
        format: String,

        /// Write the diagram to PATH instead of stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
    },
    /// Ingest Markdown/text documents into a tracers graph.
    ///
    /// Each `.md`/`.markdown`/`.txt`/`.rst` file becomes a `document` node.
    /// Markdown links between scanned documents become `references` edges;
    /// with `--symbols` (an exported code `graph.json`), backtick-quoted
    /// symbol mentions like `Graph.stats` become `references` edges to the
    /// matching code symbols — merge the result with `tracers merge`.
    Docs {
        /// Directory to scan for documents.
        dir: PathBuf,

        /// Optional exported code graph JSON used to resolve symbol mentions.
        #[arg(long)]
        symbols: Option<PathBuf>,

        /// Write the graph JSON to PATH instead of stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
    },
    /// List callable symbols with no incoming call edges.
    Roots {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum number of results.
        #[arg(long, default_value = "1000")]
        max_results: usize,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Emit one `file:line` result per line (agent-friendly).
        #[arg(long)]
        terse: bool,
    },
    /// Detect dependency cycles.
    Cycles {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,
    },
    /// Detect communities: clusters of densely connected nodes.
    Communities {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Maximum number of communities to show.
        #[arg(long, default_value = "20")]
        limit: usize,

        /// Only show communities with at least this many nodes.
        #[arg(long, default_value = "1")]
        min_size: usize,
    },
    /// List the most connected nodes (hubs / god nodes).
    Hubs {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Maximum number of results.
        #[arg(long, default_value = "20")]
        limit: usize,
    },
    /// Report coupling hotspots: symbol fan-in/out and file dependencies.
    Hotspots {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Maximum number of results per section.
        #[arg(long, default_value = "20")]
        limit: usize,
    },
    /// Explain a symbol: metadata, community, degree breakdown, neighbours.
    Explain {
        /// Symbol selector (ID, qualified name, or short name).
        symbol: String,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,
    },
    /// Report static impact of files changed relative to a git ref.
    Affected {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Git ref to compare the working tree against.
        #[arg(long, default_value = "HEAD")]
        base: String,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Maximum traversal depth for dependents lookup.
        #[arg(long, default_value = "8")]
        max_depth: usize,

        /// Maximum dependents shown per changed file.
        #[arg(long, default_value = "10")]
        max_results: usize,
    },
    /// Run an MCP server (stdio by default, or streamable-HTTP with --http)
    Mcp {
        /// Serve MCP over HTTP at this address instead of stdio
        #[arg(long)]
        http: Option<String>,
        /// Bearer token required on HTTP requests (or MCP_AUTH_TOKEN)
        #[arg(long)]
        token: Option<String>,
        /// Append JSONL query telemetry to PATH (or TRACERS_QUERY_LOG).
        #[arg(long)]
        query_log: Option<PathBuf>,
    },
    /// Report graph statistics.
    Stats {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,
    },
    /// Triage unresolved edges: breakdown by kind/language and top targets.
    Unresolved {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,
    },
    /// List supported languages.
    Languages,
    /// Report detected frameworks in the repository.
    Frameworks {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Include only files matching this glob pattern (repeatable).
        #[arg(long)]
        include: Vec<String>,

        /// Exclude files matching this glob pattern (repeatable).
        #[arg(long)]
        exclude: Vec<String>,

        /// Only analyse the given language(s).
        #[arg(long)]
        language: Option<String>,
    },
    /// Validate configuration and parser availability.
    Check {
        /// Repository path to check (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Include only files matching this glob pattern (repeatable).
        #[arg(long)]
        include: Vec<String>,

        /// Exclude files matching this glob pattern (repeatable).
        #[arg(long)]
        exclude: Vec<String>,

        /// Only analyse the given language(s).
        #[arg(long)]
        language: Option<String>,
    },
    /// Validate graph integrity: every edge target exists as a node.
    Validate {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,
    },
    /// Generate a Markdown architecture report (GRAPH_REPORT style).
    Report {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Write the report to PATH instead of stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,

        /// Output format: `markdown` (default) or `card` (self-contained
        /// HTML share card with stats, communities, and hotspots).
        #[arg(long, default_value = "markdown")]
        format: String,
    },
    /// Export an Obsidian-style wiki: one Markdown page per node.
    Wiki {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Output directory for the wiki (created if needed).
        #[arg(short = 'o', long, default_value = "wiki")]
        output: PathBuf,

        /// Also emit a docsify site (index.html + _sidebar.md) alongside the
        /// Markdown pages, ready to publish on GitHub Pages.
        #[arg(long)]
        docsify: bool,
    },
    /// Merge exported graph JSON files into one graph document.
    Merge {
        /// Graph JSON files to merge (at least two).
        inputs: Vec<PathBuf>,

        /// Write the merged document to PATH instead of stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
    },
    /// Evaluate architecture rules and report findings (CI gate via --fail-on).
    Diagnose {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Only show findings at or above this severity.
        #[arg(long, default_value = "info")]
        min_severity: String,

        /// Exit with code 2 when any finding meets this severity.
        #[arg(long)]
        fail_on: Option<String>,

        /// Output format: text, json, or sarif (SARIF 2.1.0 for code scanning).
        #[arg(long, default_value = "text")]
        format: String,

        /// Maximum number of findings to show.
        #[arg(long, default_value = "200")]
        limit: usize,

        /// Ordered layer rules for the layer_violation check, as
        /// comma-separated `name=path-prefix` pairs from most-core to most-
        /// outer (e.g. `--layers 'core=src/core,service=src/service,ui=src/ui'`).
        #[arg(long)]
        layers: Option<String>,
    },
    /// PR-review report: changed files vs a base ref, impact, and findings
    /// scoped to the change set. Composes `affected` + `diagnose`.
    Pr {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Base git ref to diff against (default: HEAD).
        #[arg(long, default_value = "HEAD")]
        base: String,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Maximum dependency depth for impact traversal.
        #[arg(long, default_value = "5")]
        max_depth: usize,

        /// Exit with code 2 when a finding in changed files meets this
        /// severity (info|warning|error).
        #[arg(long)]
        fail_on: Option<String>,

        /// Emit JSON instead of the text report.
        #[arg(long)]
        json: bool,
    },
    /// Serve the graph over a read-only HTTP query API.
    Serve {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Address to listen on.
        #[arg(long, default_value = "127.0.0.1:8080")]
        addr: String,

        /// Require `Authorization: Bearer <token>` on every request.
        #[arg(long)]
        token: Option<String>,

        /// Append JSONL query telemetry to PATH (or TRACERS_QUERY_LOG).
        #[arg(long)]
        query_log: Option<PathBuf>,
    },
    /// Benchmark context savings: query output vs reading result files.
    Bench {
        /// Symbol to benchmark (defaults to top hubs).
        symbol: Option<String>,

        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Load the graph from an exported JSON file instead of rescanning.
        #[arg(long)]
        graph: Option<PathBuf>,

        /// Traversal depth for benchmark queries.
        #[arg(long, default_value = "3")]
        depth: usize,

        /// Maximum results per query.
        #[arg(long, default_value = "200")]
        limit: usize,
    },
    /// Watch a repository and report graph diffs as files change.
    Watch {
        /// Repository path to scan (defaults to current directory).
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Include only files matching this glob pattern (repeatable).
        #[arg(long)]
        include: Vec<String>,

        /// Exclude files matching this glob pattern (repeatable).
        #[arg(long)]
        exclude: Vec<String>,

        /// Only analyse the given language(s).
        #[arg(long)]
        language: Option<String>,

        /// Disable the syntax cache.
        #[arg(long)]
        no_cache: bool,

        /// Number of parallel jobs.
        #[arg(long)]
        jobs: Option<usize>,

        /// Path to a tracers.toml configuration file.
        #[arg(long)]
        config: Option<PathBuf>,

        /// Seconds between filesystem polls.
        #[arg(long, default_value = "2")]
        interval: u64,
    },
    /// Ingest a SCIP index into a graph JSON document.
    Ingest {
        /// Path to the .scip index file.
        input: PathBuf,

        /// Write the graph document to PATH instead of stdout.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
    },
    /// Diff two exported graph JSON files.
    Diff {
        /// Graph JSON before the change.
        before: PathBuf,

        /// Graph JSON after the change.
        after: PathBuf,

        /// Emit machine-readable JSON instead of a text summary.
        #[arg(long)]
        json: bool,
    },
}
