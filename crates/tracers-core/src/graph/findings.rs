//! Deterministic architecture findings: named rules evaluated over the graph.
//!
//! Each rule inspects the graph (and community/metric analyses derived from
//! it) and emits [`Finding`]s with a stable `code`, a severity, and a source
//! location when one exists. Findings never guess: a rule reports only what
//! the graph proves (a cycle exists, a hub exceeds a threshold, a signature
//! is duplicated), matching the project's "never claim inferred resolution"
//! convention.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::edge::{EdgeKind, ResolutionStatus};
use crate::graph::{Graph, communities, metrics};
use crate::node::{Node, NodeKind};
use crate::query::{DEPENDENCY_EDGES, IMPACT_EDGES, Query};

/// Maximum findings emitted per rule, keeping reports bounded on large graphs.
const PER_RULE_LIMIT: usize = 25;
/// Symbols longer than this many lines are flagged as complexity hotspots.
const LONG_SYMBOL_LINES: u32 = 200;
/// Fan-in+fan-out at or above this marks a hub finding.
const HUB_DEGREE: usize = 30;
/// Fraction of semantic edges touching the top hubs that counts as
/// dangerous concentration.
const CONCENTRATION_RATIO: f64 = 0.5;

/// Finding severity, ordered `Error > Warning > Info`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FindingSeverity {
    Info,
    Warning,
    Error,
}

impl FindingSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            FindingSeverity::Info => "info",
            FindingSeverity::Warning => "warning",
            FindingSeverity::Error => "error",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "info" => Some(Self::Info),
            "warning" | "warn" => Some(Self::Warning),
            "error" | "err" => Some(Self::Error),
            _ => None,
        }
    }
}

/// A single rule violation or observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// Stable rule identifier, e.g. `dependency_cycle`, `hub`.
    pub code: String,
    pub severity: FindingSeverity,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

impl Finding {
    fn new(code: &str, severity: FindingSeverity, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            severity,
            message: message.into(),
            node_id: None,
            file: None,
            line: None,
        }
    }

    fn at_node(mut self, node: &Node) -> Self {
        self.node_id = Some(node.id.clone());
        self.file = node.file.clone();
        self.line = node.range.map(|r| r.start.line);
        self
    }
}

/// Evaluate every rule over `graph`. Output is sorted by severity (worst
/// first), then code, then message — deterministic for identical graphs.
pub fn evaluate(graph: &Graph) -> Vec<Finding> {
    let mut findings = Vec::new();
    dependency_cycles(graph, &mut findings);
    import_cycles(graph, &mut findings);
    hubs(graph, &mut findings);
    concentration(graph, &mut findings);
    internal_leaks(graph, &mut findings);
    long_symbols(graph, &mut findings);
    unresolved_calls(graph, &mut findings);
    duplicate_signatures(graph, &mut findings);
    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.code.cmp(&b.code))
            .then_with(|| a.message.cmp(&b.message))
    });
    findings
}

/// SCCs over dependency edges — the `cycle` rule.
fn dependency_cycles(graph: &Graph, findings: &mut Vec<Finding>) {
    let query = Query::new(graph);
    let cycles = query.cycles(DEPENDENCY_EDGES);
    let mut emitted = 0usize;
    let mut total_nodes = 0usize;
    for component in &cycles {
        // Single-node components only count with a self-loop; `cycles`
        // already filters those, but guard anyway.
        if component.len() < 2 {
            continue;
        }
        total_nodes += component.len();
        if emitted >= PER_RULE_LIMIT {
            continue;
        }
        emitted += 1;
        let names: Vec<&str> = component.iter().take(6).map(|n| n.name.as_str()).collect();
        let mut message = format!(
            "dependency cycle over {} symbol(s): {}",
            component.len(),
            names.join(" → ")
        );
        if component.len() > 6 {
            message.push_str(" → …");
        }
        let anchor = component
            .iter()
            .find(|n| n.file.is_some())
            .or_else(|| component.first());
        let mut finding = Finding::new("dependency_cycle", FindingSeverity::Error, message);
        if let Some(node) = anchor {
            finding = finding.at_node(node);
        }
        findings.push(finding);
    }
    if total_nodes > 0 && emitted == PER_RULE_LIMIT {
        findings.push(Finding::new(
            "dependency_cycle",
            FindingSeverity::Info,
            format!(
                "… further dependency cycles not listed ({} nodes in cycles)",
                total_nodes
            ),
        ));
    }
}

/// SCCs restricted to import/dependency edges — tighter than the general
/// dependency cycle because call cycles can be benign recursion.
fn import_cycles(graph: &Graph, findings: &mut Vec<Finding>) {
    let query = Query::new(graph);
    let kinds = [EdgeKind::Imports, EdgeKind::DependsOn];
    let cycles = query.cycles(&kinds);
    let mut emitted = 0usize;
    for component in &cycles {
        if component.len() < 2 || emitted >= PER_RULE_LIMIT {
            continue;
        }
        emitted += 1;
        let names: Vec<&str> = component.iter().take(6).map(|n| n.name.as_str()).collect();
        let mut message = format!(
            "import cycle over {} symbol(s): {}",
            component.len(),
            names.join(" → ")
        );
        if component.len() > 6 {
            message.push_str(" → …");
        }
        let anchor = component.iter().find(|n| n.file.is_some());
        let mut finding = Finding::new("import_cycle", FindingSeverity::Warning, message);
        if let Some(node) = anchor {
            finding = finding.at_node(node);
        }
        findings.push(finding);
    }
}

/// The `hub` rule: extremely connected symbols are change-risk concentrators.
fn hubs(graph: &Graph, findings: &mut Vec<Finding>) {
    for hub in metrics::top_hubs(graph) {
        if hub.degree < HUB_DEGREE {
            break;
        }
        if let Some(node) = graph.node(&hub.id) {
            findings.push(
                Finding::new(
                    "hub",
                    FindingSeverity::Warning,
                    format!(
                        "hub symbol with {} connections (in {}, out {})",
                        hub.degree, hub.in_degree, hub.out_degree
                    ),
                )
                .at_node(node),
            );
        }
    }
}

/// The `concentration` rule: when a small set of nodes carries most semantic
/// edges, the architecture has a single point of coupling failure.
fn concentration(graph: &Graph, findings: &mut Vec<Finding>) {
    let hubs = metrics::top_hubs(graph);
    if hubs.len() < 5 {
        return;
    }
    let top: std::collections::BTreeSet<&str> =
        hubs.iter().take(10).map(|h| h.id.as_str()).collect();
    let mut touching = 0usize;
    let mut total = 0usize;
    for edge in graph.edges() {
        if !IMPACT_EDGES.contains(&edge.kind) {
            continue;
        }
        total += 1;
        if top.contains(edge.source.as_str()) || top.contains(edge.target.as_str()) {
            touching += 1;
        }
    }
    if total == 0 {
        return;
    }
    let ratio = touching as f64 / total as f64;
    if ratio >= CONCENTRATION_RATIO {
        findings.push(Finding::new(
            "concentration",
            FindingSeverity::Warning,
            format!(
                "{:.0}% of semantic edges touch the top {} hubs — high coupling concentration",
                ratio * 100.0,
                top.len()
            ),
        ));
    }
}

/// The `internal_leak` rule: communities whose members mostly talk outside
/// their own cluster are weakly cohesive — the partition is not reflecting
/// real boundaries.
fn internal_leaks(graph: &Graph, findings: &mut Vec<Finding>) {
    let communities = communities::detect(graph);
    if communities.len() < 2 {
        return;
    }
    let mut community_of: BTreeMap<&str, usize> = BTreeMap::new();
    for community in &communities {
        for member in &community.members {
            community_of.insert(member.as_str(), community.id);
        }
    }
    // Per-community in/out semantic edge counts.
    let mut stats: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    for edge in graph.edges() {
        if matches!(
            edge.kind,
            EdgeKind::Contains | EdgeKind::Defines | EdgeKind::Exports
        ) {
            continue;
        }
        let (Some(&src), Some(&dst)) = (
            community_of.get(edge.source.as_str()),
            community_of.get(edge.target.as_str()),
        ) else {
            continue;
        };
        let entry = stats.entry(src).or_default();
        if src == dst {
            entry.0 += 1;
        } else {
            entry.1 += 1;
        }
        let entry = stats.entry(dst).or_default();
        if src != dst {
            entry.1 += 1;
        }
    }
    let mut leaks: Vec<(usize, usize, usize)> = stats
        .into_iter()
        .filter(|(_, (internal, external))| *external > 0 && *internal == 0)
        .map(|(id, (_, external))| {
            (
                id,
                external,
                communities
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.size)
                    .unwrap_or(0),
            )
        })
        .collect();
    leaks.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (id, external, size) in leaks.into_iter().take(PER_RULE_LIMIT) {
        let label = communities
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.label.as_str())
            .unwrap_or("?");
        findings.push(Finding::new(
            "internal_leak",
            FindingSeverity::Info,
            format!(
                "community \"{label}\" ({size} nodes) has {external} cross-community edges and no internal ones — boundary may be misplaced"
            ),
        ));
    }
}

/// The `complexity` rule: callable symbols spanning too many lines.
fn long_symbols(graph: &Graph, findings: &mut Vec<Finding>) {
    for hotspot in metrics::symbol_hotspots(graph) {
        if hotspot.lines <= LONG_SYMBOL_LINES {
            continue;
        }
        if let Some(node) = graph.node(&hotspot.id) {
            findings.push(
                Finding::new(
                    "complexity",
                    FindingSeverity::Warning,
                    format!("symbol spans {} lines", hotspot.lines),
                )
                .at_node(node),
            );
        }
    }
}

/// The `unresolved` rule: observed relationships whose targets could not be
/// identified. Reported honestly — never silently dropped.
fn unresolved_calls(graph: &Graph, findings: &mut Vec<Finding>) {
    let mut by_target: BTreeMap<&str, usize> = BTreeMap::new();
    let mut total = 0usize;
    for edge in graph.edges() {
        if edge.status == ResolutionStatus::Unresolved {
            total += 1;
            if edge.kind == EdgeKind::Calls {
                *by_target.entry(edge.target.as_str()).or_insert(0) += 1;
            }
        }
    }
    if total == 0 {
        return;
    }
    let mut message = format!("{total} unresolved edge(s)");
    let call_targets: usize = by_target.values().sum();
    if call_targets > 0 {
        message.push_str(&format!(" ({call_targets} unresolved call targets)"));
    }
    findings.push(Finding::new(
        "unresolved",
        FindingSeverity::Warning,
        message,
    ));
    for (target, count) in by_target.into_iter().take(PER_RULE_LIMIT) {
        findings.push(Finding::new(
            "unresolved_call",
            FindingSeverity::Info,
            format!("unresolved call target `{target}` referenced {count} time(s)"),
        ));
    }
}

/// The `duplicate` rule: callable symbols with identical names and signatures
/// in different files — likely copy-paste or a missing abstraction.
fn duplicate_signatures(graph: &Graph, findings: &mut Vec<Finding>) {
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct Key {
        kind: NodeKind,
        name: String,
        signature: String,
    }
    let mut groups: BTreeMap<Key, Vec<&Node>> = BTreeMap::new();
    for node in graph.nodes() {
        if !node.kind.is_callable() {
            continue;
        }
        let (Some(signature), Some(_file)) = (&node.signature, &node.file) else {
            continue;
        };
        if signature.trim().is_empty() {
            continue;
        }
        groups
            .entry(Key {
                kind: node.kind,
                name: node.name.clone(),
                signature: signature.clone(),
            })
            .or_default()
            .push(node);
    }
    let mut emitted = 0usize;
    for (key, members) in groups {
        if emitted >= PER_RULE_LIMIT {
            break;
        }
        let files: std::collections::BTreeSet<&str> =
            members.iter().filter_map(|n| n.file.as_deref()).collect();
        if files.len() < 2 {
            continue;
        }
        emitted += 1;
        let file_list: Vec<&str> = files.iter().take(4).copied().collect();
        let mut message = format!(
            "duplicate {} `{}` with identical signature in {} files: {}",
            key.kind.as_str(),
            key.name,
            files.len(),
            file_list.join(", ")
        );
        if files.len() > 4 {
            message.push_str(", …");
        }
        let anchor = members.iter().find(|n| n.file.is_some());
        let mut finding = Finding::new("duplicate", FindingSeverity::Warning, message);
        if let Some(node) = anchor {
            finding = finding.at_node(node);
        }
        findings.push(finding);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edge::ResolutionOrigin;
    use crate::graph::repository_node;
    use crate::node::Node;

    fn node(id: &str, kind: NodeKind, name: &str, file: &str) -> Node {
        Node::new(id, kind, name).with_file(file)
    }

    #[test]
    fn clean_graph_has_no_findings() {
        let mut graph = Graph::new();
        graph.add_node(repository_node("t")).unwrap();
        graph
            .add_node(node("file:a.py", NodeKind::File, "a.py", "a.py"))
            .unwrap();
        graph
            .add_node(node("function:a.py::f", NodeKind::Function, "f", "a.py"))
            .unwrap();
        graph
            .add_edge(crate::edge::Edge::new(
                "repository:.",
                "file:a.py",
                EdgeKind::Contains,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Syntax,
            ))
            .unwrap();
        graph
            .add_edge(crate::edge::Edge::new(
                "file:a.py",
                "function:a.py::f",
                EdgeKind::Defines,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Syntax,
            ))
            .unwrap();
        graph.finalize();
        let findings = evaluate(&graph);
        // Only possibly `unresolved`-adjacent noise; a two-node graph should
        // produce no errors or warnings.
        assert!(
            !findings
                .iter()
                .any(|f| f.severity >= FindingSeverity::Warning)
        );
    }

    #[test]
    fn dependency_cycle_is_flagged() {
        let mut graph = Graph::new();
        graph.add_node(repository_node("t")).unwrap();
        for (id, name) in [("module:a.py", "a.py"), ("module:b.py", "b.py")] {
            graph
                .add_node(node(id, NodeKind::Module, name, name))
                .unwrap();
        }
        graph
            .add_edge(crate::edge::Edge::new(
                "module:a.py",
                "module:b.py",
                EdgeKind::Imports,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Import,
            ))
            .unwrap();
        graph
            .add_edge(crate::edge::Edge::new(
                "module:b.py",
                "module:a.py",
                EdgeKind::Imports,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Import,
            ))
            .unwrap();
        graph.finalize();
        let findings = evaluate(&graph);
        assert!(findings.iter().any(|f| f.code == "dependency_cycle"));
        assert!(findings.iter().any(|f| f.code == "import_cycle"));
    }

    #[test]
    fn unresolved_edges_are_reported() {
        let mut graph = Graph::new();
        graph.add_node(repository_node("t")).unwrap();
        graph
            .add_node(node("file:a.py", NodeKind::File, "a.py", "a.py"))
            .unwrap();
        graph
            .add_node(node(
                "unresolved:python:missing",
                NodeKind::Unknown,
                "missing",
                "a.py",
            ))
            .unwrap();
        graph
            .add_edge(crate::edge::Edge::new(
                "file:a.py",
                "unresolved:python:missing",
                EdgeKind::Calls,
                ResolutionStatus::Unresolved,
                ResolutionOrigin::Syntax,
            ))
            .unwrap();
        graph.finalize();
        let findings = evaluate(&graph);
        assert!(findings.iter().any(|f| f.code == "unresolved"));
        assert!(findings.iter().any(|f| f.code == "unresolved_call"));
    }

    #[test]
    fn findings_are_deterministic() {
        let mut graph = Graph::new();
        graph.add_node(repository_node("t")).unwrap();
        graph
            .add_node(node("file:a.py", NodeKind::File, "a.py", "a.py"))
            .unwrap();
        graph
            .add_node(node("file:b.py", NodeKind::File, "b.py", "b.py"))
            .unwrap();
        graph
            .add_edge(crate::edge::Edge::new(
                "file:a.py",
                "file:b.py",
                EdgeKind::Imports,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Import,
            ))
            .unwrap();
        graph
            .add_edge(crate::edge::Edge::new(
                "file:b.py",
                "file:a.py",
                EdgeKind::Imports,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Import,
            ))
            .unwrap();
        graph.finalize();
        assert_eq!(evaluate(&graph), evaluate(&graph));
    }
}
