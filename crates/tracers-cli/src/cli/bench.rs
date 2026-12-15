//! `bench` command: estimate context-token savings versus naive file reading.
//!
//! For a small workload of graph queries (callers, callees, deps, impact) the
//! command compares two costs:
//!
//! * **naive** — the bytes of every distinct source file an agent would have
//!   to read to answer the same questions (each file counted once).
//! * **tracers** — the bytes of compact JSON the query API returns for the
//!   same results.
//!
//! Files that no longer exist on disk (e.g. graphs exported elsewhere) are
//! skipped and reported, so the ratio is never inflated by missing data.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::Result;
use tracers_core::graph::metrics;
use tracers_core::query::QueryOptions;
use tracers_core::{Graph, Node, Query};

use crate::cli::queries::resolve_target;
use crate::cli::scan::load_or_build_graph;

/// Compact JSON projection of a result node — what a query client actually
/// needs to reason about the answer.
fn node_json(node: &Node) -> serde_json::Value {
    serde_json::json!({
        "id": node.id,
        "name": node.name,
        "kind": node.kind.as_str(),
        "file": node.file,
        "line": node.range.map(|r| r.start.line),
    })
}

fn neighbor_json(neighbors: &[tracers_core::Neighbor]) -> usize {
    let values: Vec<serde_json::Value> = neighbors
        .iter()
        .map(|n| {
            serde_json::json!({
                "node": node_json(&n.node),
                "edge": n.edge.kind.as_str(),
                "depth": n.depth,
            })
        })
        .collect();
    serde_json::to_string(&values).map(|s| s.len()).unwrap_or(0)
}

struct Row {
    query: String,
    results: usize,
    files: usize,
    naive_bytes: u64,
    tracers_bytes: usize,
    missing_files: usize,
}

fn file_size(root: &Path, file: &str) -> Option<u64> {
    let path: PathBuf = root.join(file);
    std::fs::metadata(path).ok().map(|m| m.len())
}

/// Collect distinct files touched by a set of nodes, summing their sizes.
fn naive_cost(root: &Path, nodes: &[&Node]) -> (u64, usize, usize) {
    let mut files: BTreeSet<&str> = BTreeSet::new();
    for node in nodes {
        if let Some(file) = &node.file {
            files.insert(file.as_str());
        }
    }
    let mut bytes = 0u64;
    let mut missing = 0usize;
    for file in &files {
        match file_size(root, file) {
            Some(size) => bytes += size,
            None => missing += 1,
        }
    }
    (bytes, files.len(), missing)
}

fn run_query(row_name: String, root: &Path, nodes: &[&Node], tracers_bytes: usize) -> Row {
    let (naive_bytes, files, missing_files) = naive_cost(root, nodes);
    Row {
        query: row_name,
        results: nodes.len(),
        files,
        naive_bytes,
        tracers_bytes,
        missing_files,
    }
}

pub(crate) fn cmd_bench(
    symbol: Option<&str>,
    path: &Path,
    graph_file: Option<&Path>,
    depth: usize,
    limit: usize,
) -> Result<()> {
    let loaded = load_or_build_graph(path, graph_file)?;
    let graph: &Graph = &loaded.graph;
    let root = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());

    // Workload: the requested symbol, or the top hubs as representative
    // high-traffic targets.
    let selectors: Vec<String> = match symbol {
        Some(s) => vec![s.to_string()],
        None => metrics::top_hubs(graph)
            .iter()
            .take(5)
            .map(|h| h.id.clone())
            .collect(),
    };

    let query = Query::new(graph);
    let options = QueryOptions::default().with_depth(depth).with_limit(limit);

    let mut rows: Vec<Row> = Vec::new();
    let mut skipped = 0usize;

    for selector in &selectors {
        let node = match resolve_target(graph, selector) {
            Ok(node) => node,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let short = if node.name.len() > 40 {
            format!("{}…", &node.name[..40])
        } else {
            node.name.clone()
        };

        let callers = query.callers(&node.id, &options);
        rows.push(run_query(
            format!("callers {short}"),
            &root,
            &callers.iter().map(|n| &n.node).collect::<Vec<_>>(),
            neighbor_json(&callers),
        ));

        let callees = query.callees(&node.id, &options);
        rows.push(run_query(
            format!("callees {short}"),
            &root,
            &callees.iter().map(|n| &n.node).collect::<Vec<_>>(),
            neighbor_json(&callees),
        ));

        let deps = query.direct_dependencies(&node.id, &options);
        rows.push(run_query(
            format!("deps {short}"),
            &root,
            &deps.iter().map(|n| &n.node).collect::<Vec<_>>(),
            neighbor_json(&deps),
        ));

        let impact = query.impact(&node.id, &options);
        rows.push(run_query(
            format!("impact {short}"),
            &root,
            &impact.iter().map(|i| &i.node).collect::<Vec<_>>(),
            serde_json::to_string(
                &impact
                    .iter()
                    .map(|i| node_json(&i.node))
                    .collect::<Vec<_>>(),
            )
            .map(|s| s.len())
            .unwrap_or(0),
        ));
    }

    println!("Context-cost benchmark (depth {depth}, limit {limit}):");
    println!(
        "  {:<28} {:>8} {:>7} {:>12} {:>12} {:>8}",
        "query", "results", "files", "naive B", "tracers B", "ratio"
    );
    let (mut total_naive, mut total_tracers, mut total_missing) = (0u64, 0usize, 0usize);
    for row in &rows {
        total_naive += row.naive_bytes;
        total_tracers += row.tracers_bytes;
        total_missing += row.missing_files;
        let ratio = if row.tracers_bytes > 0 {
            row.naive_bytes as f64 / row.tracers_bytes as f64
        } else {
            f64::INFINITY
        };
        println!(
            "  {:<28} {:>8} {:>7} {:>12} {:>12} {:>7.1}×",
            row.query, row.results, row.files, row.naive_bytes, row.tracers_bytes, ratio
        );
    }
    let total_ratio = if total_tracers > 0 {
        total_naive as f64 / total_tracers as f64
    } else {
        f64::INFINITY
    };
    println!(
        "  {:<28} {:>8} {:>7} {:>12} {:>12} {:>7.1}×",
        "TOTAL", "", "", total_naive, total_tracers, total_ratio
    );
    if skipped > 0 {
        println!("  ({skipped} selector(s) did not resolve)");
    }
    if total_missing > 0 {
        println!("  ({total_missing} file(s) missing on disk — naive cost undercounted)");
    }
    println!("  naive = bytes of distinct result files an agent would read;");
    println!("  tracers = bytes of compact JSON query results.");
    Ok(())
}
