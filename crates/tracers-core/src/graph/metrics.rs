//! Graph metrics: hubs, file coupling and complexity hotspots.
//!
//! These are derived, read-only analyses over the built graph — they never
//! mutate it and are computed on demand by CLI commands.

use std::collections::BTreeMap;

use crate::edge::EdgeKind;
use crate::graph::Graph;
use crate::node::NodeKind;
use crate::query::IMPACT_EDGES;

/// Edge kinds counted for file-level coupling: structural dependencies plus
/// calls and references, since cross-file calls are coupling too.
const COUPLING_EDGES: &[EdgeKind] = &[
    EdgeKind::Imports,
    EdgeKind::DependsOn,
    EdgeKind::UsesType,
    EdgeKind::Inherits,
    EdgeKind::Implements,
    EdgeKind::Calls,
    EdgeKind::References,
];

/// A node ranked by total connectivity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubEntry {
    pub id: String,
    pub name: String,
    pub kind: NodeKind,
    pub file: Option<String>,
    pub in_degree: usize,
    pub out_degree: usize,
    pub degree: usize,
}

/// Kinds excluded from hub ranking: they are containers or anchors rather
/// than concepts code flows through.
fn hub_candidate(kind: NodeKind) -> bool {
    !matches!(
        kind,
        NodeKind::Repository | NodeKind::ExternalSymbol | NodeKind::Framework
    )
}

/// Rank nodes by connectivity over impact-relevant edges, most connected
/// first. Ties break on node ID for deterministic output.
pub fn top_hubs(graph: &Graph) -> Vec<HubEntry> {
    let mut hubs: Vec<HubEntry> = graph
        .nodes()
        .iter()
        .filter(|node| hub_candidate(node.kind) && !node.id.starts_with("unresolved:"))
        .map(|node| {
            let in_degree = graph
                .in_edges(&node.id)
                .iter()
                .filter(|edge| IMPACT_EDGES.contains(&edge.kind))
                .count();
            let out_degree = graph
                .out_edges(&node.id)
                .iter()
                .filter(|edge| IMPACT_EDGES.contains(&edge.kind))
                .count();
            HubEntry {
                id: node.id.clone(),
                name: node.name.clone(),
                kind: node.kind,
                file: node.file.clone(),
                in_degree,
                out_degree,
                degree: in_degree + out_degree,
            }
        })
        .filter(|hub| hub.degree > 0)
        .collect();
    hubs.sort_by(|a, b| b.degree.cmp(&a.degree).then_with(|| a.id.cmp(&b.id)));
    hubs
}

/// A directed file-to-file dependency count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCoupling {
    pub source_file: String,
    pub target_file: String,
    pub edges: usize,
}

/// Per-file dependency fan-in and fan-out totals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileAffinity {
    pub file: String,
    pub fan_in: usize,
    pub fan_out: usize,
}

/// Symbol kinds considered for hotspot ranking.
fn hotspot_candidate(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Class
            | NodeKind::Struct
            | NodeKind::Interface
            | NodeKind::Trait
            | NodeKind::Enum
            | NodeKind::Type
            | NodeKind::Namespace
            | NodeKind::Function
            | NodeKind::Method
            | NodeKind::Constructor
    )
}

/// A symbol ranked by coupling and size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotspot {
    pub id: String,
    pub name: String,
    pub kind: NodeKind,
    pub file: Option<String>,
    /// Source line span (1-based inclusive estimate from the node range).
    pub lines: u32,
    /// Approximate cyclomatic complexity when the parser computed one.
    pub complexity: Option<u32>,
    pub fan_in: usize,
    pub fan_out: usize,
}

/// Rank symbols by fan-in (then fan-out, then size). High fan-in means many
/// dependents — the classic "change is risky" signal.
pub fn symbol_hotspots(graph: &Graph) -> Vec<Hotspot> {
    let mut hotspots: Vec<Hotspot> = graph
        .nodes()
        .iter()
        .filter(|node| hotspot_candidate(node.kind))
        .map(|node| {
            let fan_in = graph
                .in_edges(&node.id)
                .iter()
                .filter(|edge| IMPACT_EDGES.contains(&edge.kind))
                .count();
            let fan_out = graph
                .out_edges(&node.id)
                .iter()
                .filter(|edge| IMPACT_EDGES.contains(&edge.kind))
                .count();
            let lines = node
                .range
                .map(|range| range.end.line.saturating_sub(range.start.line).max(1))
                .unwrap_or(0);
            let complexity = node
                .metadata
                .get("complexity")
                .and_then(|value| value.parse().ok());
            Hotspot {
                id: node.id.clone(),
                name: node.name.clone(),
                kind: node.kind,
                file: node.file.clone(),
                lines,
                complexity,
                fan_in,
                fan_out,
            }
        })
        .filter(|hotspot| hotspot.fan_in > 0 || hotspot.fan_out > 0 || hotspot.lines > 0)
        .collect();
    hotspots.sort_by(|a, b| {
        b.fan_in
            .cmp(&a.fan_in)
            .then_with(|| b.fan_out.cmp(&a.fan_out))
            .then_with(|| b.lines.cmp(&a.lines))
            .then_with(|| a.id.cmp(&b.id))
    });
    hotspots
}

/// Aggregate dependency edges into file-to-file coupling counts.
/// Only edges whose endpoints resolve to different files are counted.
pub fn coupling_pairs(graph: &Graph) -> Vec<FileCoupling> {
    let mut pairs: BTreeMap<(String, String), usize> = BTreeMap::new();
    for edge in graph.edges() {
        if !COUPLING_EDGES.contains(&edge.kind) {
            continue;
        }
        let (Some(source), Some(target)) = (graph.node(&edge.source), graph.node(&edge.target))
        else {
            continue;
        };
        let (Some(source_file), Some(target_file)) = (&source.file, &target.file) else {
            continue;
        };
        if source_file == target_file {
            continue;
        }
        *pairs
            .entry((source_file.clone(), target_file.clone()))
            .or_insert(0) += 1;
    }
    let mut result: Vec<FileCoupling> = pairs
        .into_iter()
        .map(|((source_file, target_file), edges)| FileCoupling {
            source_file,
            target_file,
            edges,
        })
        .collect();
    result.sort_by(|a, b| {
        b.edges
            .cmp(&a.edges)
            .then_with(|| a.source_file.cmp(&b.source_file))
            .then_with(|| a.target_file.cmp(&b.target_file))
    });
    result
}

/// Per-file fan-in (depended on by) and fan-out (depends on) totals derived
/// from the same edge set as [`coupling_pairs`]. Sorted by total coupling
/// descending, then file path.
pub fn file_affinity(graph: &Graph) -> Vec<FileAffinity> {
    let mut fan_in: BTreeMap<String, usize> = BTreeMap::new();
    let mut fan_out: BTreeMap<String, usize> = BTreeMap::new();
    for edge in graph.edges() {
        if !COUPLING_EDGES.contains(&edge.kind) {
            continue;
        }
        let (Some(source), Some(target)) = (graph.node(&edge.source), graph.node(&edge.target))
        else {
            continue;
        };
        let (Some(source_file), Some(target_file)) = (&source.file, &target.file) else {
            continue;
        };
        if source_file == target_file {
            continue;
        }
        *fan_out.entry(source_file.clone()).or_insert(0) += 1;
        *fan_in.entry(target_file.clone()).or_insert(0) += 1;
    }
    let mut files: BTreeMap<String, FileAffinity> = BTreeMap::new();
    for file in fan_in.keys().chain(fan_out.keys()) {
        files.entry(file.clone()).or_insert(FileAffinity {
            file: file.clone(),
            fan_in: 0,
            fan_out: 0,
        });
    }
    for (file, count) in fan_in {
        if let Some(entry) = files.get_mut(&file) {
            entry.fan_in = count;
        }
    }
    for (file, count) in fan_out {
        if let Some(entry) = files.get_mut(&file) {
            entry.fan_out = count;
        }
    }
    let mut result: Vec<FileAffinity> = files.into_values().collect();
    result.sort_by(|a, b| {
        (b.fan_in + b.fan_out)
            .cmp(&(a.fan_in + a.fan_out))
            .then_with(|| a.file.cmp(&b.file))
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edge::{Edge, EdgeKind, ResolutionOrigin, ResolutionStatus};
    use crate::node::Node;

    fn edge(source: &str, target: &str, kind: EdgeKind) -> Edge {
        Edge::new(
            source,
            target,
            kind,
            ResolutionStatus::ResolvedInternal,
            ResolutionOrigin::Syntax,
        )
    }

    fn build() -> Graph {
        let mut graph = Graph::new();
        let mut f = Node::new("function:a.ts::hub", NodeKind::Function, "hub");
        f = f.with_file("a.ts");
        graph.add_node(f).unwrap();
        for i in 0..5 {
            let mut caller = Node::new(
                format!("function:b{i}.ts::c{i}"),
                NodeKind::Function,
                format!("c{i}"),
            );
            caller = caller.with_file(format!("b{i}.ts"));
            graph.add_node(caller).unwrap();
            graph
                .add_edge(edge(
                    &format!("function:b{i}.ts::c{i}"),
                    "function:a.ts::hub",
                    EdgeKind::Calls,
                ))
                .unwrap();
        }
        // File-level import coupling a.ts -> c0.ts.
        let mut importer = Node::new("function:a.ts::imp", NodeKind::Function, "imp");
        importer = importer.with_file("a.ts");
        graph.add_node(importer).unwrap();
        graph
            .add_edge(edge(
                "function:a.ts::imp",
                "function:b0.ts::c0",
                EdgeKind::Imports,
            ))
            .unwrap();
        graph.finalize();
        graph
    }

    #[test]
    fn hubs_rank_by_degree() {
        let graph = build();
        let hubs = top_hubs(&graph);
        assert_eq!(hubs[0].id, "function:a.ts::hub");
        assert_eq!(hubs[0].in_degree, 5);
        assert_eq!(hubs[0].out_degree, 0);
    }

    #[test]
    fn hotspots_rank_by_fan_in() {
        let graph = build();
        let hotspots = symbol_hotspots(&graph);
        assert_eq!(hotspots[0].id, "function:a.ts::hub");
        assert_eq!(hotspots[0].fan_in, 5);
    }

    #[test]
    fn coupling_pairs_aggregate_cross_file_edges() {
        let graph = build();
        let pairs = coupling_pairs(&graph);
        assert_eq!(pairs.len(), 6);
        let ab = pairs
            .iter()
            .find(|p| p.source_file == "a.ts" && p.target_file == "b0.ts")
            .unwrap();
        assert_eq!(ab.edges, 1);
        let ba = pairs
            .iter()
            .find(|p| p.source_file == "b0.ts" && p.target_file == "a.ts")
            .unwrap();
        assert_eq!(ba.edges, 1);
    }

    #[test]
    fn file_affinity_reports_both_directions() {
        let graph = build();
        let affinity = file_affinity(&graph);
        let a_ts = affinity.iter().find(|a| a.file == "a.ts").unwrap();
        assert_eq!(a_ts.fan_in, 5);
        assert_eq!(a_ts.fan_out, 1);
        let b0 = affinity.iter().find(|a| a.file == "b0.ts").unwrap();
        assert_eq!(b0.fan_in, 1);
        assert_eq!(b0.fan_out, 1);
    }
}
