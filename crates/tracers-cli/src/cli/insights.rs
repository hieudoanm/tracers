//! Insight commands: communities, hubs, hotspots, explain, affected.
//!
//! These are read-only analyses over the built graph. Community detection and
//! metrics live in `tracers-core`; this module owns argument handling, git
//! integration for `affected`, and human-readable output.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use tracers_core::graph::{communities, metrics};
use tracers_core::query::QueryOptions;
use tracers_core::{Graph, Node, Query, file_id};

use crate::cli::queries::resolve_target;
use crate::cli::scan::load_or_build_graph;

fn build_graph(path: &Path, graph_file: Option<&Path>) -> Result<Graph> {
    Ok(load_or_build_graph(path, graph_file)?.graph)
}

fn location_suffix(node: &Node) -> String {
    match (&node.file, &node.range) {
        (Some(file), Some(range)) => format!(" — {file}:{}", range.start.line),
        (Some(file), None) => format!(" — {file}"),
        _ => String::new(),
    }
}

// ── communities ──────────────────────────────────────────────────────────

pub(crate) fn cmd_communities(
    path: &Path,
    graph_file: Option<&Path>,
    limit: usize,
    min_size: usize,
) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let communities = communities::detect(&graph);
    let shown: Vec<_> = communities
        .iter()
        .filter(|c| c.size >= min_size)
        .take(limit)
        .collect();

    println!(
        "Communities: {} detected ({} nodes clustered)",
        communities.len(),
        communities.iter().map(|c| c.size).sum::<usize>()
    );
    if shown.is_empty() {
        println!("  (none match --min-size)");
        return Ok(());
    }
    if communities.len() > shown.len() {
        println!("Showing {} of {}:\n", shown.len(), communities.len());
    } else {
        println!();
    }

    for community in shown {
        let files: HashSet<&str> = community
            .members
            .iter()
            .filter_map(|id| graph.node(id))
            .filter_map(|node| node.file.as_deref())
            .collect();
        println!(
            "  #{} \"{}\" — {} nodes, {} files",
            community.id,
            community.label,
            community.size,
            files.len()
        );
        // Top members by degree, for a quick sense of what the cluster is.
        let mut members: Vec<&Node> = community
            .members
            .iter()
            .filter_map(|id| graph.node(id))
            .collect();
        members.sort_by(|a, b| {
            let da = graph.out_edges(&a.id).len() + graph.in_edges(&a.id).len();
            let db = graph.out_edges(&b.id).len() + graph.in_edges(&b.id).len();
            db.cmp(&da).then_with(|| a.id.cmp(&b.id))
        });
        let preview: Vec<String> = members
            .iter()
            .take(5)
            .map(|node| format!("{} ({})", node.name, node.kind.as_str()))
            .collect();
        println!("      {}", preview.join(", "));
    }
    Ok(())
}

// ── hubs ─────────────────────────────────────────────────────────────────

pub(crate) fn cmd_hubs(path: &Path, graph_file: Option<&Path>, limit: usize) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let hubs = metrics::top_hubs(&graph);
    println!("Most connected nodes (god nodes / hubs):");
    if hubs.is_empty() {
        println!("  (none)");
        return Ok(());
    }
    for hub in hubs.iter().take(limit) {
        println!(
            "  {:>4}  in {:>4}  out {:>4}  {} [{}]{}",
            hub.degree,
            hub.in_degree,
            hub.out_degree,
            hub.name,
            hub.kind.as_str(),
            location_suffix_file(hub.file.as_deref()),
        );
        println!("        {}", hub.id);
    }
    if hubs.len() > limit {
        println!("  … {} more; increase --limit", hubs.len() - limit);
    }
    Ok(())
}

fn location_suffix_file(file: Option<&str>) -> String {
    file.map(|f| format!(" — {f}")).unwrap_or_default()
}

// ── hotspots ─────────────────────────────────────────────────────────────

pub(crate) fn cmd_hotspots(path: &Path, graph_file: Option<&Path>, limit: usize) -> Result<()> {
    let graph = build_graph(path, graph_file)?;

    println!(
        "Symbol hotspots (ranked by fan-in, then fan-out, then size; cx = approx. complexity):"
    );
    let hotspots = metrics::symbol_hotspots(&graph);
    if hotspots.is_empty() {
        println!("  (none)");
    } else {
        for h in hotspots.iter().take(limit) {
            let complexity = h
                .complexity
                .map(|c| format!("cx {c}"))
                .unwrap_or_else(|| "-".to_string());
            println!(
                "  in {:>4}  out {:>4}  {:>5} lines  {:>7}  {} [{}]{}",
                h.fan_in,
                h.fan_out,
                h.lines,
                complexity,
                h.name,
                h.kind.as_str(),
                location_suffix_file(h.file.as_deref()),
            );
            println!("        {}", h.id);
        }
        if hotspots.len() > limit {
            println!("  … {} more; increase --limit", hotspots.len() - limit);
        }
    }

    println!();
    println!("File coupling (cross-file dependency edges):");
    let pairs = metrics::coupling_pairs(&graph);
    if pairs.is_empty() {
        println!("  (none)");
    } else {
        for pair in pairs.iter().take(limit) {
            println!(
                "  {:>4}  {} -> {}",
                pair.edges, pair.source_file, pair.target_file
            );
        }
        if pairs.len() > limit {
            println!("  … {} more; increase --limit", pairs.len() - limit);
        }
    }

    println!();
    let affinity = metrics::file_affinity(&graph);
    println!("Most depended-on files (fan-in):");
    let mut by_in = affinity.clone();
    by_in.sort_by(|a, b| b.fan_in.cmp(&a.fan_in).then_with(|| a.file.cmp(&b.file)));
    for a in by_in.iter().filter(|a| a.fan_in > 0).take(limit) {
        println!("  {:>4}  {}", a.fan_in, a.file);
    }
    println!("Most dependent files (fan-out):");
    let mut by_out = affinity;
    by_out.sort_by(|a, b| b.fan_out.cmp(&a.fan_out).then_with(|| a.file.cmp(&b.file)));
    for a in by_out.iter().filter(|a| a.fan_out > 0).take(limit) {
        println!("  {:>4}  {}", a.fan_out, a.file);
    }
    Ok(())
}

// ── explain ──────────────────────────────────────────────────────────────

pub(crate) fn cmd_explain(symbol: &str, path: &Path, graph_file: Option<&Path>) -> Result<()> {
    let graph = build_graph(path, graph_file)?;
    let node = resolve_target(&graph, symbol)?;

    println!("Node: {}", node.name);
    println!("  id:          {}", node.id);
    println!("  kind:        {}", node.kind.as_str());
    if let Some(qualified) = &node.qualified_name {
        println!("  qualified:   {qualified}");
    }
    if let Some(file) = &node.file {
        match &node.range {
            Some(range) => println!(
                "  location:    {file}:{}-{}",
                range.start.line, range.end.line
            ),
            None => println!("  location:    {file}"),
        }
    }
    if let Some(language) = node.language {
        println!("  language:    {}", language.as_str());
    }
    if let Some(visibility) = node.visibility {
        println!(
            "  visibility:  {}",
            format!("{visibility:?}").to_lowercase()
        );
    }
    if let Some(exported) = node.exported {
        println!("  exported:    {exported}");
    }
    if let Some(signature) = &node.signature {
        println!("  signature:   {signature}");
    }

    // Community membership (recomputed — cheap relative to a rescan).
    let communities = communities::detect(&graph);
    if let Some(community) = communities
        .iter()
        .find(|c| c.members.iter().any(|m| m == &node.id))
    {
        println!(
            "  community:   #{} \"{}\" ({} nodes)",
            community.id, community.label, community.size
        );
    }

    // Degree breakdown by edge kind, both directions.
    let mut in_kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for edge in graph.in_edges(&node.id) {
        *in_kinds.entry(edge.kind.as_str()).or_insert(0) += 1;
    }
    let mut out_kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for edge in graph.out_edges(&node.id) {
        *out_kinds.entry(edge.kind.as_str()).or_insert(0) += 1;
    }
    let fmt_kinds = |map: &BTreeMap<&str, usize>| -> String {
        if map.is_empty() {
            return "(none)".to_string();
        }
        map.iter()
            .map(|(kind, count)| format!("{kind}={count}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!("  in-edges:    {}", fmt_kinds(&in_kinds));
    println!("  out-edges:   {}", fmt_kinds(&out_kinds));

    // Sample neighbours.
    let query = Query::new(&graph);
    let options = QueryOptions::default().with_depth(1).with_limit(8);
    let callers = query.callers(&node.id, &options);
    if !callers.is_empty() {
        println!("\nCallers:");
        for neighbor in callers {
            println!(
                "  - {} [{}] via {} ({}){}",
                neighbor.node.name,
                neighbor.node.kind.as_str(),
                neighbor.edge.kind.as_str(),
                neighbor.edge.status.as_str(),
                location_suffix(&neighbor.node),
            );
        }
    }
    let callees = query.callees(&node.id, &options);
    if !callees.is_empty() {
        println!("\nCallees:");
        for neighbor in callees {
            println!(
                "  - {} [{}] via {} ({}){}",
                neighbor.node.name,
                neighbor.node.kind.as_str(),
                neighbor.edge.kind.as_str(),
                neighbor.edge.status.as_str(),
                location_suffix(&neighbor.node),
            );
        }
    }
    Ok(())
}

// ── affected ─────────────────────────────────────────────────────────────

pub(crate) struct ChangedFile {
    /// Path relative to the scanned directory, '/'-separated.
    pub(crate) path: String,
    /// Git status letter: A, M, D, R, U (untracked).
    pub(crate) status: char,
}

fn git(args: &[&str], cwd: &Path) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .output()
        .with_context(|| format!("failed to run `git {}`", args.join(" ")))?;
    if !output.status.success() {
        bail!(
            "`git {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// List files changed relative to `base` (default HEAD), including staged,
/// unstaged, untracked and renamed files. Paths are returned relative to
/// `scan_path`.
pub(crate) fn changed_files(scan_path: &Path, base: &str) -> Result<Vec<ChangedFile>> {
    let toplevel = PathBuf::from(git(&["rev-parse", "--show-toplevel"], scan_path)?.trim());
    let top_abs = toplevel.canonicalize()?;
    let scan_abs = scan_path.canonicalize()?;
    let prefix = scan_abs
        .strip_prefix(&top_abs)
        .map_err(|_| anyhow!("{} is not inside the git worktree", scan_path.display()))?
        .to_string_lossy()
        .replace('\\', "/");

    // `git diff <base>` compares the working tree (staged + unstaged) to base.
    let diff = git(&["diff", "--name-status", base, "--"], &toplevel)?;
    let untracked = git(&["ls-files", "--others", "--exclude-standard"], &toplevel)?;

    let strip_prefix = |repo_path: &str| -> Option<String> {
        let repo_path = repo_path.trim().replace('\\', "/");
        let rel = if prefix.is_empty() {
            repo_path
        } else {
            repo_path
                .strip_prefix(&format!("{prefix}/"))
                .map(str::to_string)?
        };
        // Tracers' own output directory is never a source change.
        if rel.is_empty() || rel.starts_with(".tracers/") {
            None
        } else {
            Some(rel)
        }
    };

    let mut changed: Vec<ChangedFile> = Vec::new();
    for line in diff.lines() {
        let mut fields = line.split('\t');
        let status = fields.next().unwrap_or("").chars().next().unwrap_or('?');
        let paths: Vec<&str> = fields.collect();
        match status {
            'R' | 'C' if paths.len() >= 2 => {
                // Renames/copies: record the old path as deleted and the new
                // one under its real status.
                if let Some(old) = strip_prefix(paths[0]) {
                    changed.push(ChangedFile {
                        path: old,
                        status: 'D',
                    });
                }
                if let Some(new) = strip_prefix(paths[1]) {
                    changed.push(ChangedFile { path: new, status });
                }
            }
            _ => {
                if let Some(path) = paths.first().and_then(|p| strip_prefix(p)) {
                    changed.push(ChangedFile { path, status });
                }
            }
        }
    }
    for line in untracked.lines() {
        if let Some(path) = strip_prefix(line) {
            changed.push(ChangedFile { path, status: 'U' });
        }
    }
    changed.sort_by(|a, b| a.path.cmp(&b.path).then(a.status.cmp(&b.status)));
    changed.dedup_by(|a, b| a.path == b.path && a.status == b.status);
    Ok(changed)
}

pub(crate) fn cmd_affected(
    path: &Path,
    base: &str,
    graph_file: Option<&Path>,
    max_depth: usize,
    max_results: usize,
) -> Result<()> {
    let changed = changed_files(path, base)?;
    let graph = build_graph(path, graph_file)?;

    let mut counts: BTreeMap<char, usize> = BTreeMap::new();
    for file in &changed {
        *counts.entry(file.status).or_insert(0) += 1;
    }
    let summary = counts
        .iter()
        .map(|(status, count)| format!("{count} {}", status_desc(*status)))
        .collect::<Vec<_>>()
        .join(", ");
    println!("Changed files vs `{base}`: {} ({summary})", changed.len());

    if changed.is_empty() {
        println!("  (no changes)");
        return Ok(());
    }

    let query = Query::new(&graph);
    // Internal traversal is unbounded; --max-results only limits display.
    let options = QueryOptions::default()
        .with_depth(max_depth)
        .with_limit(usize::MAX);

    let mut impacted_union: HashSet<String> = HashSet::new();
    let mut rows: Vec<(usize, String, char, Vec<String>)> = Vec::new();
    let mut missing = 0usize;

    for file in &changed {
        let node_id = file_id(&file.path);
        let Some(node) = graph.node(&node_id) else {
            missing += 1;
            rows.push((0, file.path.clone(), file.status, Vec::new()));
            continue;
        };
        let dependents = query.reverse_dependencies_refs(&node.id, &options);
        let names: Vec<String> = dependents
            .iter()
            .take(max_results.min(10))
            .map(|n| format!("{} ({})", n.node.name, n.node.kind.as_str()))
            .collect();
        impacted_union.extend(dependents.iter().map(|n| n.node.id.clone()));
        impacted_union.remove(&node.id);
        rows.push((dependents.len(), file.path.clone(), file.status, names));
    }

    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (count, path, status, names) in &rows {
        if graph.node(&file_id(path)).is_none() {
            let reason = match status {
                'D' => "deleted — not in graph",
                'U' => "untracked — not yet scanned",
                _ => "not in graph (unsupported or excluded)",
            };
            println!("  {status}  {path} — {reason}");
            continue;
        }
        println!("  {status}  {path} — {count} impacted symbol(s)");
        for name in names {
            println!("        {name}");
        }
        if *count > names.len() {
            println!("        … {} more", count - names.len());
        }
    }

    println!(
        "\nTotal: {} unique impacted symbols across {} changed file(s) in the graph; {} changed file(s) have no graph node.",
        impacted_union.len(),
        changed.len() - missing,
        missing,
    );
    println!(
        "Note: this is static reachability — it shows what could be affected, not what is broken."
    );
    Ok(())
}

fn status_desc(status: char) -> &'static str {
    match status {
        'A' => "added",
        'M' => "modified",
        'D' => "deleted",
        'R' => "renamed",
        'C' => "copied",
        'U' => "untracked",
        _ => "changed",
    }
}
