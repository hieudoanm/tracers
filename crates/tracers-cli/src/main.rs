//! Tracers CLI entry point.

mod figlet;

mod cli;
mod mcp;
mod mcp_http;

use std::process::exit;

use anyhow::Result;
use clap::Parser;
use tracing_subscriber::{EnvFilter, fmt};

use crate::cli::commands::Commands;

/// Tracers: a high-performance, multi-language code intelligence and graph
/// analysis tool.
#[derive(Parser, Debug)]
#[command(
    name = "tracers",
    version = concat!(
        env!("CARGO_PKG_VERSION"),
        " (build ",
        env!("TRACERS_BUILD_TIME"),
        ")"
    ),
    about,
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Enable verbose logging.
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Silence all non-error output.
    #[arg(short, long, global = true)]
    quiet: bool,
}

fn main() {
    eprintln!("{}", figlet::self_banner());
    if let Err(error) = run() {
        // `{:#}` prints the full anyhow cause chain on one line; plain `{}`
        // would only show the outermost context and hide the real failure.
        eprintln!("error: {error:#}");
        exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    let filter = if cli.verbose {
        EnvFilter::new("debug")
    } else if cli.quiet {
        EnvFilter::new("error")
    } else {
        EnvFilter::new("warn")
    };
    let builder = fmt().with_env_filter(filter);
    if matches!(cli.command, Commands::Mcp { .. }) {
        builder.with_writer(std::io::stderr).init();
    } else {
        builder.init();
    }

    match cli.command {
        Commands::Mcp {
            http,
            token,
            query_log,
        } => {
            if let Some(log_path) = crate::cli::querylog::configured_path(query_log.as_deref()) {
                if let Err(err) = crate::cli::querylog::init(&log_path) {
                    eprintln!(
                        "warning: cannot open query log {}: {err}",
                        log_path.display()
                    );
                }
            }
            if let Some(addr) = http {
                mcp::run_http(
                    &addr,
                    token.or_else(|| std::env::var("MCP_AUTH_TOKEN").ok()),
                )
                .map_err(Into::into)
            } else {
                mcp::run().map_err(Into::into)
            }
        }
        Commands::Scan {
            path,
            output,
            include,
            exclude,
            language,
            no_cache,
            jobs,
            config,
            write_tracers_dir,
            no_tracers_dir,
        } => crate::cli::scan::cmd_scan(
            &path,
            output.as_deref(),
            &include,
            &exclude,
            language.as_deref(),
            no_cache,
            jobs,
            config.as_deref(),
            write_tracers_dir && !no_tracers_dir,
        ),
        Commands::Graph {
            path,
            format,
            output,
            language,
            kind,
            graph,
        } => crate::cli::graph::cmd_graph(
            &path,
            format.as_deref(),
            output.as_deref(),
            language.as_deref(),
            kind.as_deref(),
            graph.as_deref(),
        ),
        Commands::Callers {
            symbol,
            path,
            max_depth,
            max_results,
            graph,
            terse,
        } => crate::cli::queries::cmd_callers(
            &symbol,
            &path,
            max_depth,
            max_results,
            graph.as_deref(),
            terse,
        ),
        Commands::Callees {
            symbol,
            path,
            max_depth,
            max_results,
            graph,
            terse,
        } => crate::cli::queries::cmd_callees(
            &symbol,
            &path,
            max_depth,
            max_results,
            graph.as_deref(),
            terse,
        ),
        Commands::Refs {
            symbol,
            path,
            max_depth,
            max_results,
            graph,
            terse,
        } => crate::cli::queries::cmd_refs(
            &symbol,
            &path,
            max_depth,
            max_results,
            graph.as_deref(),
            terse,
        ),
        Commands::Deps {
            target,
            path,
            transitive,
            max_depth,
            max_results,
            graph,
            terse,
        } => crate::cli::queries::cmd_deps(
            &target,
            &path,
            transitive,
            max_depth,
            max_results,
            graph.as_deref(),
            terse,
        ),
        Commands::Impact {
            target,
            path,
            max_depth,
            max_results,
            graph,
            terse,
        } => crate::cli::queries::cmd_impact(
            &target,
            &path,
            max_depth,
            max_results,
            graph.as_deref(),
            terse,
        ),
        Commands::Dependents {
            target,
            path,
            max_depth,
            max_results,
            graph,
            terse,
        } => crate::cli::queries::cmd_dependents(
            &target,
            &path,
            max_depth,
            max_results,
            graph.as_deref(),
            terse,
        ),
        Commands::Reach {
            symbol,
            path,
            max_depth,
            max_results,
            graph,
            terse,
        } => crate::cli::queries::cmd_reach(
            &symbol,
            &path,
            max_depth,
            max_results,
            graph.as_deref(),
            terse,
        ),
        Commands::Diagnostics {
            path,
            max_results,
            graph,
        } => crate::cli::validate::cmd_diagnostics(&path, max_results, graph.as_deref()),
        Commands::Path {
            source,
            target,
            path,
            max_depth,
            graph,
        } => crate::cli::queries::cmd_path(&source, &target, &path, max_depth, graph.as_deref()),
        Commands::Definition {
            symbol,
            path,
            graph,
        } => crate::cli::queries::cmd_definition(&symbol, &path, graph.as_deref()),
        Commands::References {
            symbol,
            path,
            max_results,
            graph,
            terse,
        } => crate::cli::queries::cmd_references(
            &symbol,
            &path,
            max_results,
            graph.as_deref(),
            terse,
        ),
        Commands::Sequence {
            source,
            target,
            path,
            max_depth,
            graph,
            output,
        } => crate::cli::queries::cmd_sequence(
            &source,
            &target,
            &path,
            max_depth,
            graph.as_deref(),
            output.as_deref(),
        ),
        Commands::Diagram {
            kind,
            symbol,
            path,
            graph,
            max_nodes,
            format,
            output,
        } => crate::cli::diagram::cmd_diagram(
            &kind,
            symbol.as_deref(),
            &path,
            graph.as_deref(),
            output.as_deref(),
            max_nodes,
            &format,
        ),
        Commands::Docs {
            dir,
            symbols,
            output,
        } => crate::cli::docs::cmd_docs(&dir, symbols.as_deref(), output.as_deref()),
        Commands::Roots {
            path,
            max_results,
            graph,
            terse,
        } => crate::cli::queries::cmd_roots(&path, max_results, graph.as_deref(), terse),
        Commands::Cycles { path, graph } => {
            crate::cli::validate::cmd_cycles(&path, graph.as_deref())
        }
        Commands::Communities {
            path,
            graph,
            limit,
            min_size,
        } => crate::cli::insights::cmd_communities(&path, graph.as_deref(), limit, min_size),
        Commands::Hubs { path, graph, limit } => {
            crate::cli::insights::cmd_hubs(&path, graph.as_deref(), limit)
        }
        Commands::Hotspots { path, graph, limit } => {
            crate::cli::insights::cmd_hotspots(&path, graph.as_deref(), limit)
        }
        Commands::Explain {
            symbol,
            path,
            graph,
        } => crate::cli::insights::cmd_explain(&symbol, &path, graph.as_deref()),
        Commands::Affected {
            path,
            base,
            graph,
            max_depth,
            max_results,
        } => crate::cli::insights::cmd_affected(
            &path,
            &base,
            graph.as_deref(),
            max_depth,
            max_results,
        ),
        Commands::Stats { path, graph } => crate::cli::validate::cmd_stats(&path, graph.as_deref()),
        Commands::Unresolved { path, graph } => {
            crate::cli::validate::unresolved::cmd_unresolved(&path, graph.as_deref())
        }
        Commands::Languages => crate::cli::validate::cmd_languages(),
        Commands::Frameworks {
            path,
            include,
            exclude,
            language,
        } => crate::cli::validate::cmd_frameworks(&path, &include, &exclude, language.as_deref()),
        Commands::Check {
            path,
            include,
            exclude,
            language,
        } => crate::cli::validate::cmd_check(&path, &include, &exclude, language.as_deref()),
        Commands::Validate { path, graph } => {
            crate::cli::validate::cmd_validate(&path, graph.as_deref())
        }
        Commands::Report {
            path,
            graph,
            output,
            format,
        } => crate::cli::report::cmd_report(&path, graph.as_deref(), output.as_deref(), &format),
        Commands::Wiki {
            path,
            graph,
            output,
            docsify,
        } => crate::cli::report::cmd_wiki(&path, graph.as_deref(), &output, docsify),
        Commands::Merge { inputs, output } => {
            crate::cli::merge::cmd_merge(&inputs, output.as_deref())
        }
        Commands::Pr {
            path,
            base,
            graph,
            max_depth,
            fail_on,
            json,
        } => {
            let fail = match &fail_on {
                Some(name) => Some(
                    tracers_core::graph::FindingSeverity::parse(name).ok_or_else(|| {
                        anyhow::anyhow!("unknown severity `{name}` (info|warning|error)")
                    })?,
                ),
                None => None,
            };
            crate::cli::pr::cmd_pr(&path, &base, graph.as_deref(), max_depth, fail, json)
        }
        Commands::Diagnose {
            path,
            graph,
            min_severity,
            fail_on,
            format,
            limit,
            layers,
        } => {
            let min =
                tracers_core::graph::FindingSeverity::parse(&min_severity).ok_or_else(|| {
                    anyhow::anyhow!("unknown severity `{min_severity}` (info|warning|error)")
                })?;
            let fail = match &fail_on {
                Some(name) => Some(
                    tracers_core::graph::FindingSeverity::parse(name).ok_or_else(|| {
                        anyhow::anyhow!("unknown severity `{name}` (info|warning|error)")
                    })?,
                ),
                None => None,
            };
            if !matches!(format.as_str(), "text" | "json" | "sarif") {
                anyhow::bail!(
                    "unsupported diagnose format `{format}` (expected text, json or sarif)"
                );
            }
            crate::cli::findings::cmd_diagnose(
                &path,
                graph.as_deref(),
                min,
                fail,
                &format,
                limit,
                layers.as_deref(),
            )
        }
        Commands::Serve {
            path,
            graph,
            addr,
            token,
            query_log,
        } => {
            if let Some(log_path) = crate::cli::querylog::configured_path(query_log.as_deref()) {
                if let Err(err) = crate::cli::querylog::init(&log_path) {
                    eprintln!(
                        "warning: cannot open query log {}: {err}",
                        log_path.display()
                    );
                }
            }
            crate::cli::serve::cmd_serve(&path, graph.as_deref(), &addr, token)
        }
        Commands::Bench {
            symbol,
            path,
            graph,
            depth,
            limit,
        } => crate::cli::bench::cmd_bench(symbol.as_deref(), &path, graph.as_deref(), depth, limit),
        Commands::Watch {
            path,
            include,
            exclude,
            language,
            no_cache,
            jobs,
            config,
            interval,
        } => crate::cli::watch::cmd_watch(
            &path,
            &include,
            &exclude,
            language.as_deref(),
            no_cache,
            jobs,
            config.as_deref(),
            interval,
        ),
        Commands::Ingest { input, output } => {
            crate::cli::ingest::cmd_ingest(&input, output.as_deref())
        }
        Commands::Diff {
            before,
            after,
            json,
        } => crate::cli::diff::cmd_diff(&before, &after, json),
    }
}
