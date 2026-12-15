//! `diff` command: compare two exported graph documents.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::json;
use tracers_core::{EdgeKind, Graph, NodeKind, Query};
use tracers_export::import::load_graph;

struct SideStats {
    nodes: usize,
    edges: usize,
    cycles: usize,
}

fn stats(graph: &Graph) -> SideStats {
    let cycles = Query::new(graph).cycles(&[]).len();
    SideStats {
        nodes: graph.nodes().len(),
        edges: graph.edges().len(),
        cycles,
    }
}

fn degree_map(graph: &Graph) -> BTreeMap<&str, (usize, usize)> {
    let mut map: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for node in graph.nodes() {
        map.insert(node.id.as_str(), (0, 0));
    }
    for edge in graph.edges() {
        if let Some(entry) = map.get_mut(edge.source.as_str()) {
            entry.0 += 1;
        }
        if let Some(entry) = map.get_mut(edge.target.as_str()) {
            entry.1 += 1;
        }
    }
    map
}

fn cycle_keys(graph: &Graph) -> BTreeSet<Vec<String>> {
    Query::new(graph)
        .cycles(&[])
        .into_iter()
        .map(|component| {
            let mut ids: Vec<String> = component.iter().map(|n| n.id.clone()).collect();
            ids.sort();
            ids
        })
        .collect()
}

fn kind_counts<'a>(
    ids: impl Iterator<Item = &'a str>,
    graph: &'a Graph,
) -> BTreeMap<NodeKind, usize> {
    let mut counts = BTreeMap::new();
    for id in ids {
        if let Some(node) = graph.node(id) {
            *counts.entry(node.kind).or_insert(0) += 1;
        }
    }
    counts
}

pub(crate) fn cmd_diff(before: &Path, after: &Path, json_out: bool) -> Result<()> {
    let a = load_graph(before).with_context(|| format!("failed to load {}", before.display()))?;
    let b = load_graph(after).with_context(|| format!("failed to load {}", after.display()))?;

    let a_nodes: BTreeSet<&str> = a.nodes().iter().map(|n| n.id.as_str()).collect();
    let b_nodes: BTreeSet<&str> = b.nodes().iter().map(|n| n.id.as_str()).collect();
    let added_nodes: Vec<&str> = b_nodes.difference(&a_nodes).copied().collect();
    let removed_nodes: Vec<&str> = a_nodes.difference(&b_nodes).copied().collect();

    fn edge_key(e: &tracers_core::Edge) -> (&str, &str, EdgeKind) {
        (e.source.as_str(), e.target.as_str(), e.kind)
    }
    let a_edges: BTreeSet<_> = a.edges().iter().map(edge_key).collect();
    let b_edges: BTreeSet<_> = b.edges().iter().map(edge_key).collect();
    let added_edges: Vec<_> = b_edges.difference(&a_edges).copied().collect();
    let removed_edges: Vec<_> = a_edges.difference(&b_edges).copied().collect();

    let a_deg = degree_map(&a);
    let b_deg = degree_map(&b);
    type Degree = (usize, usize);
    let mut degree_changes: Vec<(&str, Degree, Degree)> = Vec::new();
    for id in a_nodes.intersection(&b_nodes) {
        let (ai, ao) = a_deg.get(id).copied().unwrap_or((0, 0));
        let (bi, bo) = b_deg.get(id).copied().unwrap_or((0, 0));
        if (ai, ao) != (bi, bo) {
            degree_changes.push((id, (ai, ao), (bi, bo)));
        }
    }
    degree_changes.sort_by_key(|(id, _, _)| *id);

    let a_cycles = cycle_keys(&a);
    let b_cycles = cycle_keys(&b);
    let new_cycles: Vec<_> = b_cycles.difference(&a_cycles).collect();
    let gone_cycles: Vec<_> = a_cycles.difference(&b_cycles).collect();

    let a_stats = stats(&a);
    let b_stats = stats(&b);

    if json_out {
        let added_by_kind: BTreeMap<String, usize> = kind_counts(added_nodes.iter().copied(), &b)
            .into_iter()
            .map(|(k, v)| (format!("{:?}", k).to_lowercase(), v))
            .collect();
        let removed_by_kind: BTreeMap<String, usize> =
            kind_counts(removed_nodes.iter().copied(), &a)
                .into_iter()
                .map(|(k, v)| (format!("{:?}", k).to_lowercase(), v))
                .collect();
        let added_edge_kinds: BTreeMap<String, usize> =
            added_edges.iter().fold(BTreeMap::new(), |mut m, e| {
                *m.entry(e.2.as_str().to_string()).or_insert(0) += 1;
                m
            });
        let removed_edge_kinds: BTreeMap<String, usize> =
            removed_edges.iter().fold(BTreeMap::new(), |mut m, e| {
                *m.entry(e.2.as_str().to_string()).or_insert(0) += 1;
                m
            });
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "before": {"file": before.display().to_string(), "nodes": a_stats.nodes, "edges": a_stats.edges, "cycles": a_stats.cycles},
                "after": {"file": after.display().to_string(), "nodes": b_stats.nodes, "edges": b_stats.edges, "cycles": b_stats.cycles},
                "nodes_added": added_nodes.len(),
                "nodes_removed": removed_nodes.len(),
                "nodes_added_by_kind": added_by_kind,
                "nodes_removed_by_kind": removed_by_kind,
                "edges_added": added_edges.len(),
                "edges_removed": removed_edges.len(),
                "edges_added_by_kind": added_edge_kinds,
                "edges_removed_by_kind": removed_edge_kinds,
                "degree_changes": degree_changes.iter().map(|(id, a, b)| json!({
                    "id": id, "before": {"in": a.0, "out": a.1}, "after": {"in": b.0, "out": b.1}
                })).collect::<Vec<_>>(),
                "cycles_added": new_cycles.len(),
                "cycles_removed": gone_cycles.len(),
            }))?
        );
        return Ok(());
    }

    println!("Graph diff: {} → {}", before.display(), after.display());
    println!(
        "  nodes: {} → {} ({} added, {} removed)",
        a_stats.nodes,
        b_stats.nodes,
        added_nodes.len(),
        removed_nodes.len()
    );
    println!(
        "  edges: {} → {} ({} added, {} removed)",
        a_stats.edges,
        b_stats.edges,
        added_edges.len(),
        removed_edges.len()
    );
    println!(
        "  cycles: {} → {} ({} new, {} resolved)",
        a_stats.cycles,
        b_stats.cycles,
        new_cycles.len(),
        gone_cycles.len()
    );

    if !added_nodes.is_empty() {
        println!("\nAdded nodes ({}):", added_nodes.len());
        for (kind, count) in kind_counts(added_nodes.iter().copied(), &b) {
            println!("  {}: {}", kind.as_str(), count);
        }
        for node in b
            .nodes()
            .iter()
            .filter(|n| added_nodes.contains(&n.id.as_str()))
            .take(10)
        {
            println!("    + {} [{}] {}", node.name, node.kind.as_str(), node.id);
        }
        if added_nodes.len() > 10 {
            println!("    … {} more", added_nodes.len() - 10);
        }
    }
    if !removed_nodes.is_empty() {
        println!("\nRemoved nodes ({}):", removed_nodes.len());
        for (kind, count) in kind_counts(removed_nodes.iter().copied(), &a) {
            println!("  {}: {}", kind.as_str(), count);
        }
        for node in a
            .nodes()
            .iter()
            .filter(|n| removed_nodes.contains(&n.id.as_str()))
            .take(10)
        {
            println!("    - {} [{}] {}", node.name, node.kind.as_str(), node.id);
        }
        if removed_nodes.len() > 10 {
            println!("    … {} more", removed_nodes.len() - 10);
        }
    }
    if !degree_changes.is_empty() {
        println!("\nDegree changes ({}):", degree_changes.len());
        for (id, (ai, ao), (bi, bo)) in degree_changes.iter().take(15) {
            println!("  {}: in {}→{}, out {}→{}", id, ai, bi, ao, bo);
        }
        if degree_changes.len() > 15 {
            println!("  … {} more", degree_changes.len() - 15);
        }
    }
    if !new_cycles.is_empty() {
        println!("\nNew dependency cycles:");
        for cycle in new_cycles.iter().take(5) {
            println!("  cycle: {}", cycle.join(" → "));
        }
    }
    Ok(())
}
