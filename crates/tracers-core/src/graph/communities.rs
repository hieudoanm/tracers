//! Community (cluster) detection over the code graph.
//!
//! Communities are computed with a deterministic Louvain-style local-moving
//! pass over the undirected projection of semantic edges. Only relationship
//! edges participate — structural edges such as `contains` and `defines` are
//! excluded so clusters reflect how symbols actually depend on each other,
//! not just which file they were declared in.
//!
//! Determinism: nodes are visited in sorted ID order, candidate communities
//! are scanned in sorted order, and ties keep the incumbent community. The
//! same graph always produces the same partition.

use std::collections::{BTreeMap, HashMap};

use crate::edge::EdgeKind;
use crate::graph::Graph;
use crate::node::NodeKind;

/// Edge kinds that express a semantic relationship between two code entities.
/// `contains`, `defines`, `exports` and framework edges are excluded: they
/// describe ownership, not interaction.
pub const COMMUNITY_EDGES: &[EdgeKind] = &[
    EdgeKind::Calls,
    EdgeKind::References,
    EdgeKind::UsesType,
    EdgeKind::Inherits,
    EdgeKind::Implements,
    EdgeKind::Imports,
    EdgeKind::DependsOn,
    EdgeKind::Overrides,
];

/// Louvain resolution parameter. 1.0 is the standard modularity resolution.
const RESOLUTION: f64 = 1.0;

/// Safety bound on local-moving passes. Convergence is normally reached in a
/// handful of passes; the cap only guards pathological inputs.
const MAX_PASSES: usize = 100;

/// Node kinds that take part in community detection. Repository roots,
/// external symbols and framework nodes are excluded — they are anchors, not
/// cluster members.
fn participates(kind: NodeKind) -> bool {
    !matches!(
        kind,
        NodeKind::Repository | NodeKind::ExternalSymbol | NodeKind::Framework
    )
}

/// A detected community: a set of node IDs that are densely connected to
/// each other relative to the rest of the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Community {
    /// Sequential, deterministic identifier (0-based, ordered by size).
    pub id: usize,
    /// Human-readable label derived from member file locations or names.
    pub label: String,
    /// Number of member nodes.
    pub size: usize,
    /// Sorted member node IDs.
    pub members: Vec<String>,
}

/// Detect communities in `graph`. Returns an empty vector for graphs with no
/// participating nodes or edges.
pub fn detect(graph: &Graph) -> Vec<Community> {
    let adjacency = build_adjacency(graph);
    if adjacency.is_empty() {
        return Vec::new();
    }

    // Weighted degrees and total weight (2m in modularity terms).
    let mut degree: HashMap<&str, f64> = HashMap::new();
    let mut total_weight = 0.0f64;
    for (node, neighbors) in &adjacency {
        let d: f64 = neighbors.values().sum();
        degree.insert(node.as_str(), d);
        total_weight += d;
    }
    if total_weight <= 0.0 {
        return Vec::new();
    }

    // Initial partition: every node in its own community keyed by node ID.
    let mut community_of: HashMap<String, String> = adjacency
        .keys()
        .map(|id| (id.clone(), id.clone()))
        .collect();
    // tot[c] = sum of weighted degrees of members of community c.
    let mut tot: HashMap<String, f64> = HashMap::new();
    for (node, d) in &degree {
        *tot.entry(community_of[*node].clone()).or_insert(0.0) += d;
    }

    let mut order: Vec<&str> = adjacency.keys().map(String::as_str).collect();
    order.sort_unstable();

    for _ in 0..MAX_PASSES {
        let mut moved = false;
        for &node in &order {
            let k_i = degree[node];
            if k_i <= 0.0 {
                continue;
            }
            let old_comm = community_of[node].clone();
            // Remove node from its community totals before scoring candidates.
            if let Some(t) = tot.get_mut(&old_comm) {
                *t -= k_i;
            }

            // Weight from this node to each neighbouring community.
            let mut k_in: BTreeMap<String, f64> = BTreeMap::new();
            if let Some(neighbors) = adjacency.get(node) {
                for (other, w) in neighbors {
                    let comm = community_of[other.as_str()].clone();
                    *k_in.entry(comm).or_insert(0.0) += w;
                }
            }
            // The (now emptied-of-i) old community is always a candidate.
            k_in.entry(old_comm.clone()).or_insert(0.0);

            let mut best_comm = old_comm.clone();
            let mut best_gain = f64::NEG_INFINITY;
            for (comm, kin) in &k_in {
                let t = tot.get(comm).copied().unwrap_or(0.0);
                let gain = kin - RESOLUTION * k_i * t / total_weight;
                // BTreeMap iteration is sorted; strict `>` keeps the first
                // (lexicographically smallest) community on ties.
                if gain > best_gain {
                    best_gain = gain;
                    best_comm = comm.clone();
                }
            }

            let moved_to = best_comm != old_comm;
            community_of.insert(node.to_string(), best_comm.clone());
            *tot.entry(best_comm).or_insert(0.0) += k_i;
            if moved_to {
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }

    // Group members by final community key.
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (node, comm) in &community_of {
        groups.entry(comm.clone()).or_default().push(node.clone());
    }

    // Sort members first so the group ordering below is fully deterministic
    // (group insertion order came from a HashMap and must not leak through).
    let mut grouped: Vec<(String, Vec<String>)> = groups
        .into_iter()
        .map(|(key, mut members)| {
            members.sort();
            (key, members)
        })
        .collect();
    // Deterministic community IDs: largest first, ties by smallest member ID.
    grouped.sort_by(|a, b| {
        b.1.len()
            .cmp(&a.1.len())
            .then_with(|| a.1.first().cmp(&b.1.first()))
    });

    grouped
        .into_iter()
        .enumerate()
        .map(|(id, (_key, members))| {
            let label = label_community(graph, &degree, &members);
            Community {
                id,
                label,
                size: members.len(),
                members,
            }
        })
        .collect()
}

/// Build the weighted undirected adjacency used by community detection.
fn build_adjacency(graph: &Graph) -> HashMap<String, HashMap<String, f64>> {
    let mut adjacency: HashMap<String, HashMap<String, f64>> = HashMap::new();
    for edge in graph.edges() {
        if !COMMUNITY_EDGES.contains(&edge.kind) {
            continue;
        }
        let (Some(source), Some(target)) = (graph.node(&edge.source), graph.node(&edge.target))
        else {
            continue;
        };
        if !participates(source.kind) || !participates(target.kind) || source.id == target.id {
            continue;
        }
        *adjacency
            .entry(source.id.clone())
            .or_default()
            .entry(target.id.clone())
            .or_insert(0.0) += 1.0;
        *adjacency
            .entry(target.id.clone())
            .or_default()
            .entry(source.id.clone())
            .or_insert(0.0) += 1.0;
    }
    adjacency
}

/// Derive a stable, human-readable label for a community. A community with a
/// clear hub (a member whose weighted degree is at least 2) is named after
/// that hub — the "god node" of the cluster. Otherwise the label is the most
/// common top-level directory among member files, falling back to `community`.
fn label_community(graph: &Graph, degree: &HashMap<&str, f64>, members: &[String]) -> String {
    // Highest-degree member, ties broken by node ID.
    let mut hub: Option<(&String, f64)> = None;
    for member in members {
        let d = degree.get(member.as_str()).copied().unwrap_or(0.0);
        let replace = match hub {
            None => true,
            Some((_, best_d)) => d > best_d || (d == best_d && member < hub.unwrap().0),
        };
        if replace {
            hub = Some((member, d));
        }
    }
    if let Some((id, d)) = hub {
        if d >= 2.0 {
            if let Some(node) = graph.node(id) {
                return node.name.clone();
            }
        }
    }

    let mut areas: BTreeMap<String, usize> = BTreeMap::new();
    for member in members {
        if let Some(node) = graph.node(member) {
            if let Some(file) = &node.file {
                let area = file.split('/').next().unwrap_or(file).to_string();
                *areas.entry(area).or_insert(0) += 1;
            }
        }
    }
    if let Some((area, _)) = areas
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
    {
        // max_by with the tie-break above yields the lexicographically
        // smallest area on equal counts.
        return area.clone();
    }
    "community".to_string()
}

/// Map every participating node ID to its community index, for callers that
/// need per-node assignment without member lists.
pub fn assignments(graph: &Graph) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for community in detect(graph) {
        for member in community.members {
            map.insert(member, community.id);
        }
    }
    map
}

/// Community sizes only (id → size), cheapest form for statistics.
pub fn sizes(graph: &Graph) -> BTreeMap<usize, usize> {
    detect(graph).into_iter().map(|c| (c.id, c.size)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edge::{Edge, ResolutionOrigin, ResolutionStatus};
    use crate::node::Node;

    fn node(id: &str, kind: NodeKind) -> Node {
        Node::new(id, kind, id)
    }

    fn edge(source: &str, target: &str, kind: EdgeKind) -> Edge {
        Edge::new(
            source,
            target,
            kind,
            ResolutionStatus::ResolvedInternal,
            ResolutionOrigin::Syntax,
        )
    }

    fn graph(nodes: Vec<Node>, edges: Vec<Edge>) -> Graph {
        let mut graph = Graph::new();
        for node in nodes {
            graph.add_node(node).unwrap();
        }
        for edge in edges {
            graph.add_edge(edge).unwrap();
        }
        graph.finalize();
        graph
    }

    #[test]
    fn empty_graph_has_no_communities() {
        let g = graph(vec![], vec![]);
        assert!(detect(&g).is_empty());
    }

    #[test]
    fn isolated_nodes_have_no_community() {
        // Nodes without any qualifying relationship edge do not participate
        // in clustering — a singleton "community" carries no information.
        let g = graph(
            vec![
                node("function:a.ts::f", NodeKind::Function),
                node("function:b.ts::g", NodeKind::Function),
            ],
            vec![],
        );
        assert!(detect(&g).is_empty());
    }

    #[test]
    fn dense_cluster_is_detected() {
        // Two triangles joined by a single bridge edge.
        let nodes = vec![
            node("function:a.ts::a1", NodeKind::Function),
            node("function:a.ts::a2", NodeKind::Function),
            node("function:a.ts::a3", NodeKind::Function),
            node("function:b.ts::b1", NodeKind::Function),
            node("function:b.ts::b2", NodeKind::Function),
            node("function:b.ts::b3", NodeKind::Function),
        ];
        let mut edges = vec![
            edge("function:a.ts::a1", "function:a.ts::a2", EdgeKind::Calls),
            edge("function:a.ts::a2", "function:a.ts::a3", EdgeKind::Calls),
            edge("function:a.ts::a3", "function:a.ts::a1", EdgeKind::Calls),
            edge("function:b.ts::b1", "function:b.ts::b2", EdgeKind::Calls),
            edge("function:b.ts::b2", "function:b.ts::b3", EdgeKind::Calls),
            edge("function:b.ts::b3", "function:b.ts::b1", EdgeKind::Calls),
            edge("function:a.ts::a1", "function:b.ts::b1", EdgeKind::Calls),
        ];
        edges.extend(vec![
            edge("function:a.ts::a1", "function:a.ts::a2", EdgeKind::Calls),
            edge("function:b.ts::b1", "function:b.ts::b2", EdgeKind::Calls),
        ]);
        let g = graph(nodes, edges);
        let communities = detect(&g);
        // Two dense clusters should be separated despite the bridge.
        assert_eq!(communities.len(), 2, "communities: {communities:?}");
        let a = communities
            .iter()
            .find(|c| c.members.iter().any(|m| m.contains("a1")))
            .unwrap();
        assert!(a.members.iter().all(|m| m.contains("a.ts")));
    }

    #[test]
    fn contains_edges_do_not_cluster() {
        // A file containing symbols must not glue them into one community.
        let nodes = vec![
            node("file:a.ts", NodeKind::File),
            node("function:a.ts::f", NodeKind::Function),
            node("function:a.ts::g", NodeKind::Function),
        ];
        let edges = vec![
            edge("file:a.ts", "function:a.ts::f", EdgeKind::Contains),
            edge("file:a.ts", "function:a.ts::g", EdgeKind::Contains),
        ];
        let g = graph(nodes, edges);
        // No COMMUNITY_EDGES => nodes have no adjacency entries... but the
        // file node does participate; with no qualifying edges the adjacency
        // is empty and detect returns nothing.
        assert!(detect(&g).is_empty());
    }

    #[test]
    fn detection_is_deterministic() {
        let nodes: Vec<Node> = (0..12)
            .map(|i| node(&format!("function:f{i}.ts::s{i}"), NodeKind::Function))
            .collect();
        let mut edges = Vec::new();
        for i in 0..12 {
            edges.push(edge(
                &format!("function:f{}.ts::s{}", i, i),
                &format!("function:f{}.ts::s{}", (i + 1) % 12, (i + 1) % 12),
                EdgeKind::Calls,
            ));
        }
        let g = graph(nodes, edges);
        let first = detect(&g);
        let second = detect(&g);
        assert_eq!(first, second);
    }
}
