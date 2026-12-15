//! Query commands: callers, callees, refs, deps, impact, path, roots.

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use tracers_core::query::resolve_unique;
use tracers_core::{EdgeKind, Graph, Node, Query, QueryOptions, file_id, module_id, package_id};

use crate::cli::scan::load_or_build_graph;

fn build_graph(path: &Path, graph_file: Option<&Path>) -> Result<Graph> {
    Ok(load_or_build_graph(path, graph_file)?.graph)
}

/// Resolve a user-supplied selector to a node.
///
/// Accepts canonical node IDs (`function:src/a.ts::foo`, `file:src/a.ts`),
/// repository-relative file/module/package paths, and symbol selectors
/// (qualified name, short name, or ID tail).
pub(crate) fn resolve_target(graph: &Graph, selector: &str) -> Result<Node> {
    if let Some(node) = graph.node(selector) {
        return Ok(node.clone());
    }
    // Accept `./src/a.ts` as well as `src/a.ts` for file-like selectors.
    let normalized = selector.strip_prefix("./").unwrap_or(selector);
    for candidate in [
        file_id(normalized),
        module_id(normalized),
        package_id(normalized),
    ] {
        if let Some(node) = graph.node(&candidate) {
            return Ok(node.clone());
        }
    }
    resolve_unique(graph, selector)
        .cloned()
        .map_err(anyhow::Error::msg)
}

fn node_options(max_depth: usize, max_results: usize) -> QueryOptions {
    QueryOptions::default()
        .with_depth(max_depth)
        .with_limit(max_results)
}

fn location_suffix(node: &Node) -> String {
    match (&node.file, &node.range) {
        (Some(file), Some(range)) => format!(" — {file}:{}", range.start.line),
        (Some(file), None) => format!(" — {file}"),
        _ => String::new(),
    }
}

/// Fetch one extra row so we can tell "exactly max_results results" apart
/// from "results were truncated".
fn fetch_limit(max_results: usize) -> usize {
    max_results.saturating_add(1)
}

/// `file:line` location for terse output, falling back to the node ID.
fn terse_location(node: &Node) -> String {
    match (&node.file, &node.range) {
        (Some(file), Some(range)) => format!("{file}:{}", range.start.line),
        (Some(file), None) => file.clone(),
        _ => node.id.clone(),
    }
}

/// One result per line: `file:line<TAB>name<TAB>kind<TAB>edge_kind`.
fn print_terse_neighbors(neighbors: &[tracers_core::Neighbor], max_results: usize) {
    for neighbor in neighbors.iter().take(max_results) {
        let node = &neighbor.node;
        println!(
            "{}\t{}\t{}\t{}",
            terse_location(node),
            node.name,
            node.kind.as_str(),
            neighbor.edge.kind.as_str(),
        );
    }
}

fn print_neighbors(
    heading: &str,
    selector: &str,
    neighbors: &[tracers_core::Neighbor],
    max_results: usize,
    terse: bool,
) {
    if terse {
        print_terse_neighbors(neighbors, max_results);
        if neighbors.len() > max_results {
            eprintln!("… result limit reached; refine with --max-results or --max-depth");
        }
        return;
    }
    println!("{heading} of `{selector}`:");
    if neighbors.is_empty() {
        println!("  (none)");
        return;
    }
    for neighbor in neighbors.iter().take(max_results) {
        let node = &neighbor.node;
        let origin = match neighbor.edge.origin {
            tracers_core::ResolutionOrigin::Syntax => String::new(),
            other => format!(", {}", other.as_str()),
        };
        println!(
            "  - {} [{}] via {} ({}){} depth {}{}",
            node.name,
            node.kind.as_str(),
            neighbor.edge.kind.as_str(),
            neighbor.edge.status.as_str(),
            origin,
            neighbor.depth,
            location_suffix(node),
        );
        println!("    {}", node.id);
    }
    if neighbors.len() > max_results {
        println!("  … result limit reached; refine with --max-results or --max-depth");
    }
}

pub(crate) fn cmd_callers(
    symbol: &str,
    path: &Path,
    max_depth: usize,
    max_results: usize,
    graph_file: Option<&Path>,
    terse: bool,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, symbol)?;
    let query = Query::new(&graph);
    let options = node_options(max_depth, fetch_limit(max_results));
    let callers = query.callers(&node.id, &options);
    print_neighbors("Callers", symbol, &callers, max_results, terse);
    Ok(())
}

pub(crate) fn cmd_callees(
    symbol: &str,
    path: &Path,
    max_depth: usize,
    max_results: usize,
    graph_file: Option<&Path>,
    terse: bool,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, symbol)?;
    let query = Query::new(&graph);
    let options = node_options(max_depth, fetch_limit(max_results));
    let callees = query.callees(&node.id, &options);
    print_neighbors("Callees", symbol, &callees, max_results, terse);
    Ok(())
}

pub(crate) fn cmd_refs(
    symbol: &str,
    path: &Path,
    max_depth: usize,
    max_results: usize,
    graph_file: Option<&Path>,
    terse: bool,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, symbol)?;
    let query = Query::new(&graph);
    // A call site is also a reference, so `refs` covers calls, references
    // and type usages; `callers` remains the calls-only view.
    let options = node_options(max_depth, fetch_limit(max_results)).with_edges(&[
        EdgeKind::Calls,
        EdgeKind::References,
        EdgeKind::UsesType,
    ]);
    let references = query.reverse_traverse(&node.id, &options, &[]);
    print_neighbors("References", symbol, &references, max_results, terse);
    Ok(())
}

pub(crate) fn cmd_deps(
    target: &str,
    path: &Path,
    transitive: bool,
    max_depth: usize,
    max_results: usize,
    graph_file: Option<&Path>,
    terse: bool,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, target)?;
    let query = Query::new(&graph);
    let deps = if transitive {
        let options = node_options(max_depth, fetch_limit(max_results));
        query.transitive_dependencies(&node.id, &options)
    } else {
        // Direct dependencies are depth-1 regardless of --max-depth.
        let options = node_options(1, fetch_limit(max_results));
        query.direct_dependencies(&node.id, &options)
    };
    if terse {
        print_terse_neighbors(&deps, max_results);
        return Ok(());
    }
    println!(
        "Dependencies of `{target}`{}:",
        if transitive {
            " (transitive)"
        } else {
            " (direct)"
        }
    );
    if deps.is_empty() {
        println!("  (none)");
    } else {
        for neighbor in deps.iter().take(max_results) {
            let node = &neighbor.node;
            println!(
                "  - {} [{}] via {} ({}) depth {}{}",
                node.name,
                node.kind.as_str(),
                neighbor.edge.kind.as_str(),
                neighbor.edge.status.as_str(),
                neighbor.depth,
                location_suffix(node),
            );
            println!("    {}", node.id);
        }
        if deps.len() > max_results {
            println!("  … result limit reached; refine with --max-results or --max-depth");
        }
    }
    Ok(())
}

pub(crate) fn cmd_impact(
    target: &str,
    path: &Path,
    max_depth: usize,
    max_results: usize,
    graph_file: Option<&Path>,
    terse: bool,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, target)?;
    let query = Query::new(&graph);
    let options = node_options(max_depth, fetch_limit(max_results));
    let impacts = query.impact(&node.id, &options);

    if terse {
        for impact in impacts.iter().take(max_results) {
            println!(
                "{}\t{}\t{}",
                terse_location(&impact.node),
                impact.node.name,
                impact.node.kind.as_str(),
            );
        }
        return Ok(());
    }
    println!("Impact of `{target}` (static reachability, not runtime breakage):");
    if impacts.is_empty() {
        println!("  (none)");
    } else {
        for impact in impacts.iter().take(max_results) {
            println!(
                "  - {} [{}] depth {}",
                impact.node.name,
                impact.node.kind.as_str(),
                impact.depth,
            );
            if impact.path.len() > 1 {
                let chain = impact
                    .path
                    .iter()
                    .map(|node| node.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" -> ");
                println!("    path: {chain}");
            }
            if !impact.via.is_empty() {
                let via = impact
                    .via
                    .iter()
                    .map(|kind| kind.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                println!("    via: {via}");
            }
            println!("    {}", impact.node.id);
        }
        if impacts.len() > max_results {
            println!("  … result limit reached; refine with --max-results or --max-depth");
        }
    }
    Ok(())
}

pub(crate) fn cmd_path(
    source: &str,
    target: &str,
    path: &Path,
    max_depth: usize,
    graph_file: Option<&Path>,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let source_node = resolve_target(&graph, source)?;
    let target_node = resolve_target(&graph, target)?;
    let query = Query::new(&graph);
    let options = node_options(max_depth, usize::MAX);
    let result = query.path(&source_node.id, &target_node.id, &options);

    if !result.found {
        println!("No path found from `{source}` to `{target}` within depth {max_depth}.");
        return Ok(());
    }

    println!("Path from `{source}` to `{target}`:");
    for (index, node) in result.nodes.iter().enumerate() {
        if index == 0 {
            println!("  {}", node.id);
            continue;
        }
        let edge = result
            .edges
            .get(index - 1)
            .ok_or_else(|| anyhow!("path result is internally inconsistent"))?;
        println!(
            "  --{} ({})--> {}",
            edge.kind.as_str(),
            edge.status.as_str(),
            node.id
        );
    }
    Ok(())
}

pub(crate) fn cmd_dependents(
    target: &str,
    path: &Path,
    max_depth: usize,
    max_results: usize,
    graph_file: Option<&Path>,
    terse: bool,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, target)?;
    let query = Query::new(&graph);
    let options = node_options(max_depth, fetch_limit(max_results));
    let dependents = query.reverse_dependencies_refs(&node.id, &options);
    print_neighbors("Dependents", target, &dependents, max_results, terse);
    Ok(())
}

pub(crate) fn cmd_reach(
    symbol: &str,
    path: &Path,
    max_depth: usize,
    max_results: usize,
    graph_file: Option<&Path>,
    terse: bool,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, symbol)?;
    let query = Query::new(&graph);
    let options = node_options(max_depth, fetch_limit(max_results));
    let reachable = query.reachable(&node.id, &options);
    print_neighbors("Reachable nodes", symbol, &reachable, max_results, terse);
    Ok(())
}

pub(crate) fn cmd_roots(
    path: &Path,
    max_results: usize,
    graph_file: Option<&Path>,
    terse: bool,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let query = Query::new(&graph);
    let roots = query.no_incoming_calls();

    if terse {
        for node in roots.iter().take(max_results) {
            println!(
                "{}\t{}\t{}",
                terse_location(node),
                node.name,
                node.kind.as_str(),
            );
        }
        return Ok(());
    }
    println!("Callable symbols with no incoming `calls` edges (entry-point candidates):");
    if roots.is_empty() {
        println!("  (none)");
    } else {
        for node in roots.iter().take(max_results) {
            println!(
                "  - {} [{}]{}",
                node.name,
                node.kind.as_str(),
                location_suffix(node),
            );
            println!("    {}", node.id);
        }
        if roots.len() > max_results {
            println!(
                "  … {} more; increase --max-results to see them",
                roots.len() - max_results
            );
        }
    }
    println!(
        "\nNote: this is not a dead-code report. Dynamic dispatch, reflection,\n\
         exported entry points, tests and callbacks can all legitimately have\n\
         no statically visible caller."
    );
    Ok(())
}

/// `definition <symbol>` — LSP-style "go to definition" summary.
pub(crate) fn cmd_definition(symbol: &str, path: &Path, graph_file: Option<&Path>) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, symbol)?;
    println!("Definition of `{symbol}`:");
    println!("  name:          {}", node.name);
    println!("  kind:          {}", node.kind.as_str());
    if let Some(q) = &node.qualified_name {
        println!("  qualified:     {q}");
    }
    if let Some(sig) = &node.signature {
        println!("  signature:     {sig}");
    }
    match (&node.file, &node.range) {
        (Some(file), Some(range)) => {
            println!(
                "  location:      {file}:{}:{}-{}:{}",
                range.start.line, range.start.column, range.end.line, range.end.column
            );
        }
        (Some(file), None) => println!("  location:      {file}"),
        _ => {}
    }
    if let Some(lang) = node.language {
        println!("  language:      {}", lang.as_str());
    }
    if let Some(parent) = &node.parent {
        println!("  parent:        {parent}");
    }
    if let Some(vis) = &node.visibility {
        println!("  visibility:    {vis:?}");
    }
    if let Some(exp) = node.exported {
        println!("  exported:      {exp}");
    }
    for (key, value) in &node.metadata {
        println!("  {key}: {value}");
    }
    println!("  id:            {}", node.id);
    Ok(())
}

/// `references <symbol>` — all incoming edges (usages) of a symbol.
pub(crate) fn cmd_references(
    symbol: &str,
    path: &Path,
    max_results: usize,
    graph_file: Option<&Path>,
    terse: bool,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, symbol)?;
    let mut incoming: Vec<(&tracers_core::Edge, &Node)> = graph
        .in_edges(&node.id)
        .into_iter()
        .filter_map(|edge| graph.node(&edge.source).map(|src| (edge, src)))
        .collect();
    incoming.sort_by(|a, b| {
        a.0.kind
            .cmp(&b.0.kind)
            .then(a.1.name.cmp(&b.1.name))
            .then(a.0.source.cmp(&b.0.source))
    });
    incoming.dedup_by(|a, b| a.0.source == b.0.source && a.0.kind == b.0.kind);

    if terse {
        for (edge, src) in incoming.iter().take(max_results) {
            println!(
                "{}\t{}\t{}\t{}",
                terse_location(src),
                src.name,
                src.kind.as_str(),
                edge.kind.as_str()
            );
        }
        return Ok(());
    }

    println!("References to `{}` ({} incoming):", node.id, incoming.len());
    if incoming.is_empty() {
        println!("  (none)");
        return Ok(());
    }
    let mut last_kind = None;
    for (edge, src) in incoming.iter().take(max_results) {
        if last_kind != Some(edge.kind) {
            println!("  [{}]", edge.kind.as_str());
            last_kind = Some(edge.kind);
        }
        println!(
            "    {} [{}]{} ({})",
            src.name,
            src.kind.as_str(),
            location_suffix(src),
            edge.status.as_str()
        );
        println!("      {}", src.id);
    }
    if incoming.len() > max_results {
        println!(
            "  … {} more; increase --max-results",
            incoming.len() - max_results
        );
    }
    Ok(())
}

/// `sequence <source> <target>` — Mermaid sequence diagram of a call path.
pub(crate) fn cmd_sequence(
    source: &str,
    target: &str,
    path: &Path,
    max_depth: usize,
    graph_file: Option<&Path>,
    output: Option<&Path>,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let source_node = resolve_target(&graph, source)?;
    let target_node = resolve_target(&graph, target)?;
    let query = Query::new(&graph);
    let options = node_options(max_depth, usize::MAX);
    let result = query.path(&source_node.id, &target_node.id, &options);
    if !result.found {
        anyhow::bail!("no path found from `{source}` to `{target}` within depth {max_depth}");
    }

    // Mermaid participant aliases: N1, N2, … with display names as comments.
    let mut aliases: Vec<String> = Vec::new();
    let mut alias_of: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for node in &result.nodes {
        let alias = format!("N{}", aliases.len() + 1);
        aliases.push(format!("participant {alias} as {}", mermaid_name(node)));
        alias_of.insert(node.id.clone(), alias);
    }

    let mut lines = vec!["sequenceDiagram".to_string()];
    lines.extend(aliases);
    for (i, edge) in result.edges.iter().enumerate() {
        let src = result.nodes[i].id.as_str();
        let dst = result.nodes[i + 1].id.as_str();
        let (a, b) = (
            alias_of.get(src).cloned().unwrap_or_default(),
            alias_of.get(dst).cloned().unwrap_or_default(),
        );
        let label = edge.kind.as_str().replace('_', " ");
        lines.push(format!("    {a}->>{b}: {label}"));
    }
    let mermaid = lines.join("\n") + "\n";

    match output {
        Some(path) => {
            std::fs::write(path, &mermaid)
                .with_context(|| format!("failed to write {}", path.display()))?;
            eprintln!("Wrote sequence diagram to {}", path.display());
        }
        None => print!("{mermaid}"),
    }
    Ok(())
}

fn mermaid_name(node: &Node) -> String {
    let raw = node.name.replace(['"', '\n'], " ");
    // Mermaid participant labels can't contain certain chars; keep it short.
    let short: String = raw.chars().take(40).collect();
    format!("\"{short}\"")
}
