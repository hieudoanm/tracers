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
}
