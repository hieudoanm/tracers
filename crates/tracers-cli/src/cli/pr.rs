//! `pr` command: PR-review report — changed files vs a base ref, their
//! static impact, and architecture findings scoped to the change set.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;
use tracers_core::Query;
use tracers_core::file_id;
use tracers_core::graph::{FindingSeverity, evaluate_findings_with_layers};
use tracers_core::query::QueryOptions;

use crate::cli::insights::changed_files;
use crate::cli::scan::load_or_build_graph;

pub(crate) fn cmd_pr(
    path: &Path,
    base: &str,
    graph_file: Option<&Path>,
    max_depth: usize,
    fail_on: Option<FindingSeverity>,
    json_out: bool,
) -> Result<()> {
    let changed = changed_files(path, base)?;
    let loaded = load_or_build_graph(path, graph_file)?;
    let graph = &loaded.graph;

    let query = Query::new(graph);
    let options = QueryOptions::default()
        .with_depth(max_depth)
        .with_limit(usize::MAX);

    let mut impacted_union: BTreeSet<String> = BTreeSet::new();
    let mut rows: Vec<(usize, String, char)> = Vec::new();
    let mut missing = 0usize;
    for file in &changed {
        let node_id = file_id(&file.path);
        let Some(node) = graph.node(&node_id) else {
            missing += 1;
            continue;
        };
        let dependents = query.reverse_dependencies_refs(&node.id, &options);
        impacted_union.extend(dependents.iter().map(|n| n.node.id.clone()));
        impacted_union.remove(&node.id);
        rows.push((dependents.len(), file.path.clone(), file.status));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    // Findings touching changed files (by node file) — the PR-relevant
    // slice of `diagnose`.
    let changed_paths: BTreeSet<&str> = changed.iter().map(|f| f.path.as_str()).collect();
    let findings = evaluate_findings_with_layers(graph, &[]);
    let scoped: Vec<_> = findings
        .iter()
        .filter(|f| {
            f.file
                .as_deref()
                .is_some_and(|file| changed_paths.contains(file))
        })
        .collect();

    if json_out {
        let payload = serde_json::json!({
            "base": base,
            "changed_files": changed.len(),
            "impacted_symbols": impacted_union.len(),
            "files_without_graph_node": missing,
            "findings_in_changed_files": scoped.len(),
            "top_impacted": rows.iter().take(20).map(|(count, path, status)| serde_json::json!({
                "path": path, "status": status.to_string(), "impacted": count,
            })).collect::<Vec<_>>(),
            "findings": scoped.iter().take(100).map(|f| serde_json::to_value(f).unwrap_or_default()).collect::<Vec<_>>(),
        });
        println!("{}", serde_json::to_string_pretty(&payload)?);
    } else {
        println!("PR review vs `{base}`:");
        println!(
            "  {} changed file(s), {} impacted symbol(s), {} finding(s) in changed files",
            changed.len(),
            impacted_union.len(),
            scoped.len()
        );
        if changed.is_empty() {
            println!("  (no changes)");
        }
        for (count, path, status) in rows.iter().take(20) {
            println!("  {status}  {path} — {count} impacted symbol(s)");
        }
        if rows.len() > 20 {
            println!("  … {} more changed files", rows.len() - 20);
        }
        if missing > 0 {
            println!("  ({missing} changed file(s) have no graph node)");
        }
        if !scoped.is_empty() {
            println!("\nFindings in changed files:");
            for f in scoped.iter().take(30) {
                let loc = f
                    .file
                    .as_deref()
                    .map(|file| format!(" [{file}]"))
                    .unwrap_or_default();
                println!("  {} {}: {}{}", f.severity.as_str(), f.code, f.message, loc);
            }
            if scoped.len() > 30 {
                println!("  … {} more", scoped.len() - 30);
            }
        }
    }

    if let Some(threshold) = fail_on {
        let triggered = scoped.iter().any(|f| f.severity >= threshold);
        if triggered {
            anyhow::bail!(
                "pr check failed: finding at or above `{}` severity in changed files",
                threshold.as_str()
            );
        }
    }
    Ok(())
}
