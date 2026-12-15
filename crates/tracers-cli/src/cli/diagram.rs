//! `diagram` command — typed Mermaid renderers over the code graph.
//!
//! Kinds: `flowchart` (optionally scoped to a symbol's neighborhood),
//! `class` (type members + heritage), `pie` (node counts by kind),
//! `mindmap` (repository → communities → files), `layered` (communities
//! ordered by their dependency direction).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result, bail};
use tracers_core::graph::communities;
use tracers_core::{EdgeKind, Graph, Node, NodeKind, Query, QueryOptions};

use crate::cli::queries::resolve_target;
use crate::cli::scan::{graph_html, load_or_build_graph};

const EGO_DEPTH: usize = 2;
const DIAGRAM_TEMPLATE: &str = include_str!("../diagram_template.html");

/// Diagram kinds that take part in renderers (anchors and placeholders
/// excluded).
fn participates(kind: NodeKind) -> bool {
    !matches!(
        kind,
        NodeKind::Repository
            | NodeKind::ExternalSymbol
            | NodeKind::Framework
            | NodeKind::Unknown
            | NodeKind::File
            | NodeKind::Module
            | NodeKind::Package
            | NodeKind::Namespace
    )
}

pub(crate) fn cmd_diagram(
    kind: &str,
    selector: Option<&str>,
    path: &Path,
    graph_file: Option<&Path>,
    output: Option<&Path>,
    max_nodes: usize,
    format: &str,
) -> Result<()> {
    let graph = load_or_build_graph(path, graph_file)?.graph;
    if format == "html" {
        return html_diagram(&graph, kind, selector, path, output, max_nodes);
    }
    if format == "svg" {
        return svg_diagram(&graph, kind, output);
    }
    if format != "mermaid" {
        bail!("unknown format `{format}` (expected mermaid, html, or svg)");
    }
    let mermaid = match kind {
        "flowchart" => flowchart(&graph, selector, path, max_nodes)?,
        "class" => {
            let Some(selector) = selector else {
                bail!("`diagram class` requires a type selector");
            };
            let node = resolve_target(&graph, selector)?;
            class_diagram(&graph, &node)?
        }
        "pie" => pie(&graph, selector, path)?,
        "mindmap" => mindmap(&graph, selector, path, max_nodes),
        "layered" => layered(&graph, max_nodes),
        "dataflow" | "radial" => {
            bail!("diagram kind `{kind}` is only available with --format html")
        }
        "lifecycle" => lifecycle(&graph, selector, path, max_nodes)?,
        "workflow" => workflow(&graph, max_nodes),
        "sequence" => diagram_sequence(&graph, selector, path)?,
        "architecture" => architecture(&graph, selector, path, max_nodes)?,
        other => bail!(
            "unknown diagram kind `{other}` (expected flowchart, class, pie, mindmap, layered, dataflow, radial, lifecycle, workflow, sequence, or architecture)"
        ),
    };
    match output {
        Some(path) => {
            std::fs::write(path, &mermaid)
                .with_context(|| format!("failed to write {}", path.display()))?;
            eprintln!("Wrote {kind} diagram to {}", path.display());
        }
        None => print!("{mermaid}"),
    }
    Ok(())
}

// ── svg (server-side export) ─────────────────────────────────────────────

const COMMUNITY_COLORS: &[&str] = &[
    "#58a6ff", "#3fb950", "#f2cc60", "#bc8cff", "#f778ba", "#56d4dd", "#ffa657", "#7ee787",
    "#d2a8ff", "#79c0ff", "#ff9bce", "#a5d6ff", "#ffd8a8", "#c9d1d9",
];

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Server-side SVG export of the community-layered architecture view —
/// the same topology as `diagram layered` but rendered directly, no
/// Mermaid/JS dependency.
fn svg_diagram(graph: &Graph, kind: &str, output: Option<&Path>) -> Result<()> {
    if kind != "layered" {
        bail!("svg export currently supports only `layered` (got `{kind}`)");
    }
    let (detected, order, weights) = layer_order(graph);
    if detected.is_empty() {
        bail!("no communities detected");
    }
    let cols: Vec<usize> = order.into_iter().take(15).collect();
    let col_of: HashMap<usize, usize> = cols.iter().enumerate().map(|(i, c)| (*c, i)).collect();
    let col_w = 300.0f64;
    let header = 60.0f64;
    let row_h = 22.0f64;
    let pad = 30.0f64;
    let gap = 60.0f64;

    // Box height from member count (cap displayed members).
    let mut boxes: Vec<(usize, f64, f64)> = Vec::new(); // (comm_id, x, h)
    let mut max_h = 0.0f64;
    for (i, &cid) in cols.iter().enumerate() {
        let community = detected.iter().find(|c| c.id == cid).unwrap();
        let shown = community
            .members
            .iter()
            .filter(|id| graph.node(id).is_some_and(|n| participates(n.kind)))
            .count()
            .min(20);
        let h = (shown as f64 + 2.0) * row_h + 40.0;
        boxes.push((cid, i as f64 * (col_w + gap) + pad, h));
        max_h = max_h.max(h);
    }
    let total_w = cols.len() as f64 * (col_w + gap) + pad * 2.0;
    let total_h = header + max_h + pad * 2.0;
    let degree = degree_map(graph);

    let mut svg = String::new();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"0 0 {:.0} {:.0}\" font-family=\"monospace\">\n",
        total_w, total_h, total_w, total_h
    ));
    svg.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#0d1117\"/>\n");
    // Edges first (under boxes).
    for (&(a, b), count) in &weights {
        let (Some(&ca), Some(&cb)) = (col_of.get(&a), col_of.get(&b)) else {
            continue;
        };
        let (Some(&(_, xa, ha)), Some(&(_, xb, _))) = (
            boxes.iter().find(|(id, _, _)| *id == a),
            boxes.iter().find(|(id, _, _)| *id == b),
        ) else {
            continue;
        };
        let _ = (ca, cb, ha);
        let x1 = xa + col_w;
        let y1 = header + pad + max_h / 2.0;
        let x2 = xb;
        let y2 = y1;
        let mx = (x1 + x2) / 2.0;
        svg.push_str(&format!(
            "<path d=\"M{:.0},{:.0} C{:.0},{:.0} {:.0},{:.0} {:.0},{:.0}\" fill=\"none\" stroke=\"#58a6ff\" stroke-width=\"1.2\" stroke-opacity=\"0.5\" marker-end=\"url(#arr)\"/>\n",
            x1, y1, mx, y1, mx, y2, x2, y2
        ));
        if *count > 1 {
            svg.push_str(&format!(
                "<text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"middle\" font-size=\"10\" fill=\"#8b949e\">{}</text>\n",
                mx, y1 - 6.0, count
            ));
        }
    }
    svg.push_str("<defs><marker id=\"arr\" viewBox=\"0 -5 10 10\" refX=\"9\" refY=\"0\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto\"><path d=\"M0,-5L10,0L0,5\" fill=\"#58a6ff\"/></marker></defs>\n");
    // Community boxes.
    for (cid, x, h) in &boxes {
        let community = detected.iter().find(|c| c.id == *cid).unwrap();
        let color = COMMUNITY_COLORS[*cid % COMMUNITY_COLORS.len()];
        svg.push_str(&format!(
            "<rect x=\"{:.0}\" y=\"{:.0}\" width=\"{:.0}\" height=\"{:.0}\" rx=\"8\" fill=\"#161b22\" stroke=\"{}\" stroke-width=\"1.5\"/>\n",
            x, header + pad, col_w, h, color
        ));
        svg.push_str(&format!(
            "<text x=\"{:.0}\" y=\"{:.0}\" font-size=\"13\" font-weight=\"bold\" fill=\"#e6edf3\">{}</text>\n",
            x + 12.0,
            header + pad + 20.0,
            xml_escape(&format!("{} · {}", community.label, community.size))
        ));
        let mut members: Vec<&Node> = community
            .members
            .iter()
            .filter_map(|id| graph.node(id))
            .filter(|n| participates(n.kind))
            .collect();
        sort_by_importance(&mut members, &degree);
        for (i, node) in members.iter().take(20).enumerate() {
            let name: String = node.name.chars().take(34).collect();
            svg.push_str(&format!(
                "<text x=\"{:.0}\" y=\"{:.0}\" font-size=\"10\" fill=\"#c9d1d9\">{}</text>\n",
                x + 12.0,
                header + pad + 40.0 + i as f64 * row_h,
                xml_escape(&name)
            ));
        }
        if members.len() > 20 {
            svg.push_str(&format!(
                "<text x=\"{:.0}\" y=\"{:.0}\" font-size=\"10\" fill=\"#8b949e\">… {} more</text>\n",
                x + 12.0,
                header + pad + 40.0 + 20.0 * row_h,
                members.len() - 20
            ));
        }
    }
    svg.push_str("</svg>\n");

    match output {
        Some(path) => {
            std::fs::write(path, &svg)
                .with_context(|| format!("failed to write {}", path.display()))?;
            eprintln!("Wrote layered diagram (svg) to {}", path.display());
        }
        None => print!("{svg}"),
    }
    Ok(())
}

/// Embed the graph plus precomputed communities into the interactive HTML
/// diagram page. The page renders every diagram kind client-side, so the
/// requested KIND only selects the initial tab.
fn html_diagram(
    graph: &Graph,
    kind: &str,
    selector: Option<&str>,
    path: &Path,
    output: Option<&Path>,
    max_nodes: usize,
) -> Result<()> {
    if !matches!(
        kind,
        "flowchart"
            | "class"
            | "pie"
            | "mindmap"
            | "layered"
            | "dataflow"
            | "radial"
            | "lifecycle"
            | "workflow"
            | "sequence"
            | "architecture"
    ) {
        bail!(
            "unknown diagram kind `{kind}` (expected flowchart, class, pie, mindmap, layered, dataflow, radial, lifecycle, workflow, sequence, or architecture)"
        );
    }
    let detected = communities::detect(graph);
    let communities: Vec<serde_json::Value> = detected
        .iter()
        .map(|c| {
            serde_json::json!({
                "id": c.id,
                "label": c.label,
                "size": c.size,
                "members": c.members,
            })
        })
        .collect();
    let nodes: Vec<serde_json::Value> = graph
        .nodes()
        .iter()
        .map(|n| serde_json::to_value(n).unwrap_or(serde_json::Value::Null))
        .collect();
    // Strip `sites` (source ranges) — the diagram only needs topology, and
    // they dominate payload size on large graphs.
    let edges: Vec<serde_json::Value> = graph
        .edges()
        .iter()
        .map(|e| {
            serde_json::json!({
                "source": e.source,
                "target": e.target,
                "kind": e.kind.as_str(),
                "status": e.status,
            })
        })
        .collect();
    let payload = serde_json::json!({
        "kind": kind,
        "selector": selector,
        "maxNodes": max_nodes,
        "repository": path.file_name().map(|n| n.to_string_lossy().to_string()),
        "nodes": nodes,
        "edges": edges,
        "communities": communities,
    });
    let json = serde_json::to_string(&payload).context("failed to serialize diagram data")?;
    let html = graph_html(DIAGRAM_TEMPLATE, &json);
    match output {
        Some(path) => {
            std::fs::write(path, &html)
                .with_context(|| format!("failed to write {}", path.display()))?;
            eprintln!("Wrote {kind} diagram (html) to {}", path.display());
        }
        None => print!("{html}"),
    }
    Ok(())
}

// ── shared helpers ────────────────────────────────────────────────────────

fn label(node: &Node) -> String {
    node.name.replace('"', "'").replace('\n', " ")
}

/// Node IDs within `depth` hops of `root` over structural edge kinds.
fn ego_set(graph: &Graph, root: &str, depth: usize) -> BTreeSet<String> {
    const KINDS: &[EdgeKind] = &[
        EdgeKind::Calls,
        EdgeKind::Imports,
        EdgeKind::References,
        EdgeKind::UsesType,
        EdgeKind::Inherits,
        EdgeKind::Implements,
        EdgeKind::DependsOn,
    ];
    let mut seen: BTreeSet<String> = BTreeSet::from([root.to_string()]);
    let mut frontier = vec![root.to_string()];
    for _ in 0..depth {
        let mut next = Vec::new();
        for id in &frontier {
            for edge in graph.edges() {
                if !KINDS.contains(&edge.kind) {
                    continue;
                }
                let other = if edge.source == *id {
                    Some(edge.target.as_str())
                } else if edge.target == *id {
                    Some(edge.source.as_str())
                } else {
                    None
                };
                if let Some(other) = other {
                    if seen.insert(other.to_string()) {
                        next.push(other.to_string());
                    }
                }
            }
        }
        frontier = next;
    }
    seen
}

/// Pick renderable nodes: the ego set when scoped, otherwise the highest
/// degree nodes. Deterministic ordering by degree desc, then ID.
fn select_nodes(
    graph: &Graph,
    selector: Option<&str>,
    path: &Path,
    max_nodes: usize,
) -> Result<Vec<Node>> {
    let scope: Option<BTreeSet<String>> = match selector {
        Some(selector) => {
            let target = resolve_target(graph, selector)?;
            Some(ego_set(graph, &target.id, EGO_DEPTH))
        }
        None => None,
    };
    let mut nodes: Vec<Node> = graph
        .nodes()
        .iter()
        .filter(|node| participates(node.kind))
        .filter(|node| scope.as_ref().is_none_or(|set| set.contains(&node.id)))
        .cloned()
        .collect();
    if nodes.is_empty() {
        bail!(
            "no renderable nodes{}",
            selector.map(|_| " in scope").unwrap_or("")
        );
    }
    let degree: HashMap<&str, usize> = {
        let mut degree: HashMap<&str, usize> = HashMap::new();
        for edge in graph.edges() {
            *degree.entry(edge.source.as_str()).or_default() += 1;
            *degree.entry(edge.target.as_str()).or_default() += 1;
        }
        degree
    };
    nodes.sort_by(|a, b| {
        degree
            .get(b.id.as_str())
            .copied()
            .unwrap_or(0)
            .cmp(&degree.get(a.id.as_str()).copied().unwrap_or(0))
            .then_with(|| a.id.cmp(&b.id))
    });
    nodes.truncate(max_nodes);
    let _ = path;
    Ok(nodes)
}

/// Node ID → total edge degree, for importance-ordered layouts.
fn degree_map(graph: &Graph) -> HashMap<String, usize> {
    let mut degree: HashMap<String, usize> = HashMap::new();
    for edge in graph.edges() {
        *degree.entry(edge.source.clone()).or_default() += 1;
        *degree.entry(edge.target.clone()).or_default() += 1;
    }
    degree
}

/// Sort members by importance (degree desc) then ID for stable output.
fn sort_by_importance(members: &mut [&Node], degree: &HashMap<String, usize>) {
    members.sort_by(|a, b| {
        degree
            .get(&b.id)
            .copied()
            .unwrap_or(0)
            .cmp(&degree.get(&a.id).copied().unwrap_or(0))
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// Collapse parallel edges between the same pair into one labeled edge.
fn edge_labels<'a>(
    graph: &'a Graph,
    ids: &BTreeSet<String>,
) -> BTreeMap<(String, String), BTreeSet<&'a str>> {
    let mut edges: BTreeMap<(String, String), BTreeSet<&'a str>> = BTreeMap::new();
    for edge in graph.edges() {
        if !ids.contains(&edge.source) || !ids.contains(&edge.target) {
            continue;
        }
        edges
            .entry((edge.source.clone(), edge.target.clone()))
            .or_default()
            .insert(edge.kind.as_str());
    }
    edges
}

// ── flowchart ─────────────────────────────────────────────────────────────

fn flowchart(
    graph: &Graph,
    selector: Option<&str>,
    path: &Path,
    max_nodes: usize,
) -> Result<String> {
    let nodes = select_nodes(graph, selector, path, max_nodes)?;
    let ids: BTreeSet<String> = nodes.iter().map(|n| n.id.clone()).collect();

    // Community assignment for subgraph grouping.
    let detected = communities::detect(graph);
    let mut member_of: HashMap<&str, (&communities::Community, usize)> = HashMap::new();
    for (rank, community) in detected.iter().enumerate() {
        for member in &community.members {
            member_of.insert(member.as_str(), (community, rank));
        }
    }

    let mut out = String::from("flowchart TD\n");
    // Group selected nodes by community, largest communities first.
    let mut groups: BTreeMap<usize, (String, Vec<&Node>)> = BTreeMap::new();
    let mut other: Vec<&Node> = Vec::new();
    for node in &nodes {
        match member_of.get(node.id.as_str()) {
            Some((community, _)) => {
                groups
                    .entry(community.id)
                    .or_insert_with(|| (community.label.clone(), Vec::new()))
                    .1
                    .push(node);
            }
            None => other.push(node),
        }
    }
    let mut group_list: Vec<(String, Vec<&Node>)> = groups.into_values().collect();
    group_list.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));

    let mut id_of: HashMap<String, String> = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        id_of.insert(node.id.clone(), format!("n{i}"));
    }

    for (i, (name, members)) in group_list.iter().enumerate() {
        out.push_str(&format!(
            "    subgraph g{i}[\"{}\"]\n",
            name.replace('"', "'")
        ));
        for node in members {
            let id = &id_of[&node.id];
            out.push_str(&format!("        {id}[\"{}\"]\n", label(node)));
        }
        out.push_str("    end\n");
    }
    if !other.is_empty() {
        out.push_str("    subgraph gOther[\"other\"]\n");
        for node in &other {
            let id = &id_of[&node.id];
            out.push_str(&format!("        {id}[\"{}\"]\n", label(node)));
        }
        out.push_str("    end\n");
    }

    for ((source, target), kinds) in edge_labels(graph, &ids) {
        let (a, b) = (&id_of[&source], &id_of[&target]);
        let mut kinds: Vec<&str> = kinds.into_iter().collect();
        kinds.sort_unstable();
        out.push_str(&format!("    {a} -->|\"{}\"| {b}\n", kinds.join(", ")));
    }
    Ok(out)
}

// ── class ────────────────────────────────────────────────────────────────

const TYPE_KINDS: &[NodeKind] = &[
    NodeKind::Class,
    NodeKind::Struct,
    NodeKind::Interface,
    NodeKind::Trait,
    NodeKind::Enum,
    NodeKind::Type,
];

fn class_diagram(graph: &Graph, resolved: &Node) -> Result<String> {
    // Accept a member selector too: `Graph.stats` → the `Graph` type.
    let owned;
    let ty = if TYPE_KINDS.contains(&resolved.kind) {
        resolved
    } else if let Some(qn) = resolved.qualified_name.as_deref() {
        let type_qn = qn.rsplit_once('.').map(|(head, _)| head).unwrap_or(qn);
        owned = graph
            .nodes()
            .iter()
            .find(|n| TYPE_KINDS.contains(&n.kind) && n.qualified_name.as_deref() == Some(type_qn))
            .or_else(|| {
                graph
                    .nodes()
                    .iter()
                    .find(|n| TYPE_KINDS.contains(&n.kind) && n.name == type_qn)
            })
            .cloned();
        match &owned {
            Some(node) => node,
            None => bail!(
                "`{}` is not a type and has no enclosing type",
                resolved.name
            ),
        }
    } else {
        bail!("`{}` is not a type", resolved.name);
    };
    let prefix = ty.qualified_name.as_deref().unwrap_or(ty.name.as_str());
    let member_kinds = [
        NodeKind::Method,
        NodeKind::Function,
        NodeKind::Constructor,
        NodeKind::Property,
        NodeKind::Constant,
        NodeKind::Variable,
    ];
    let mut members: Vec<&Node> = graph
        .nodes()
        .iter()
        .filter(|node| {
            if !member_kinds.contains(&node.kind) {
                return false;
            }
            let Some(qn) = node.qualified_name.as_deref() else {
                return false;
            };
            // Direct members only: `Type.member`, not `Type.method.local`.
            qn.strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('.') && !rest[1..].contains('.'))
        })
        .collect();
    members.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));

    let mut out = String::from("classDiagram\n");
    out.push_str(&format!("    class {} {{\n", label(ty)));
    for member in members.iter().take(60) {
        let sig = if matches!(
            member.kind,
            NodeKind::Method | NodeKind::Function | NodeKind::Constructor
        ) {
            format!("{}()", member.name)
        } else {
            member.name.clone()
        };
        out.push_str(&format!("        +{}\n", sig.replace('"', "'")));
    }
    if members.len() > 60 {
        out.push_str(&format!("        +… {} more\n", members.len() - 60));
    }
    out.push_str("    }\n");

    // Heritage: source inherits/implements target.
    for edge in graph.edges() {
        let kind_label = match edge.kind {
            EdgeKind::Inherits => Some("<|--"),
            EdgeKind::Implements => Some("<|.."),
            EdgeKind::Overrides => Some("<|--"),
            _ => None,
        };
        let Some(rel) = kind_label else { continue };
        let (child, parent) = (graph.node(&edge.source), graph.node(&edge.target));
        let (Some(child), Some(parent)) = (child, parent) else {
            continue;
        };
        let touches = edge.source == ty.id
            || edge.target == ty.id
            || members
                .iter()
                .any(|m| m.id == edge.source || m.id == edge.target);
        if !touches {
            continue;
        }
        out.push_str(&format!("    {} {} {}\n", label(parent), rel, label(child)));
    }
    Ok(out)
}

// ── pie ──────────────────────────────────────────────────────────────────

fn pie(graph: &Graph, selector: Option<&str>, path: &Path) -> Result<String> {
    let nodes = select_nodes(graph, selector, path, usize::MAX)?;
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for node in &nodes {
        *counts.entry(node.kind.as_str().to_string()).or_default() += 1;
    }
    let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let scope = if selector.is_some() { " (scoped)" } else { "" };
    let mut out = format!("pie title \"Nodes by kind{scope}\"\n");
    for (kind, count) in counts.iter().take(20) {
        out.push_str(&format!("    \"{kind}\" : {count}\n"));
    }
    Ok(out)
}

// ── mindmap ──────────────────────────────────────────────────────────────

fn mindmap(graph: &Graph, selector: Option<&str>, path: &Path, max_nodes: usize) -> String {
    let detected = communities::detect(graph);
    let mut out = String::from("mindmap\n");
    let root = match selector {
        Some(selector) => resolve_target(graph, selector)
            .map(|n| n.name.clone())
            .unwrap_or_else(|_| "repository".to_string()),
        None => graph
            .nodes()
            .iter()
            .find(|n| n.kind == NodeKind::Repository)
            .map(|n| n.name.clone())
            .unwrap_or_else(|| "repository".to_string()),
    };
    out.push_str(&format!("  root(({}))\n", root.replace('"', "'")));

    // Top communities by size, each expanding to its most-connected files.
    let mut communities_sorted = detected;
    communities_sorted.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.id.cmp(&b.id)));
    let mut budget = max_nodes.saturating_sub(1);
    for community in communities_sorted.iter().take(12) {
        if budget == 0 {
            break;
        }
        out.push_str(&format!("    {}\n", community.label.replace('"', "'")));
        budget = budget.saturating_sub(1);
        // Files contributing most members to this community.
        let mut file_scores: BTreeMap<&str, usize> = BTreeMap::new();
        for member in &community.members {
            if let Some(node) = graph.node(member) {
                if let Some(file) = &node.file {
                    *file_scores.entry(file.as_str()).or_default() += 1;
                }
            }
        }
        let mut files: Vec<(&str, usize)> = file_scores.into_iter().collect();
        files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        for (file, _) in files.into_iter().take(4).take(budget) {
            let name = file.rsplit('/').next().unwrap_or(file);
            out.push_str(&format!("      {}\n", name.replace('"', "'")));
            budget = budget.saturating_sub(1);
        }
    }
    let _ = path;
    out
}

// ── layered ──────────────────────────────────────────────────────────────

/// Community-level dependency DAG: topo-ordered community ids plus
/// inter-community edge weights. Shared by the mermaid `layered`
/// renderer and the SVG export.
type LayerOrder = (
    Vec<communities::Community>,
    Vec<usize>,
    BTreeMap<(usize, usize), usize>,
);

fn layer_order(graph: &Graph) -> LayerOrder {
    let detected = communities::detect(graph);
    let mut comm_of: HashMap<&str, usize> = HashMap::new();
    for community in &detected {
        for member in &community.members {
            comm_of.insert(member.as_str(), community.id);
        }
    }
    // Inter-community edge weights over call/import/reference kinds.
    let mut weights: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for edge in graph.edges() {
        if !matches!(
            edge.kind,
            EdgeKind::Calls | EdgeKind::Imports | EdgeKind::References | EdgeKind::DependsOn
        ) {
            continue;
        }
        let (Some(a), Some(b)) = (
            comm_of.get(edge.source.as_str()),
            comm_of.get(edge.target.as_str()),
        ) else {
            continue;
        };
        if a != b {
            *weights.entry((*a, *b)).or_default() += 1;
        }
    }
    // Kahn topological sort, deterministic by (in-degree, community size desc, id).
    let mut indegree: BTreeMap<usize, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for community in &detected {
        indegree.entry(community.id).or_default();
    }
    for &(a, b) in weights.keys() {
        adjacency.entry(a).or_default().insert(b);
        *indegree.entry(b).or_default() += 1;
    }
    let mut ready: Vec<usize> = indegree
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(id, _)| *id)
        .collect();
    let size_of: HashMap<usize, usize> = detected.iter().map(|c| (c.id, c.size)).collect();
    ready.sort_by(|a, b| size_of.get(b).cmp(&size_of.get(a)).then_with(|| a.cmp(b)));
    let mut order: Vec<usize> = Vec::new();
    while let Some(id) = ready.first().copied() {
        ready.remove(0);
        order.push(id);
        if let Some(next) = adjacency.get(&id) {
            for &target in next {
                if let Some(d) = indegree.get_mut(&target) {
                    *d -= 1;
                    if *d == 0 {
                        ready.push(target);
                    }
                }
            }
        }
        ready.sort_by(|a, b| size_of.get(b).cmp(&size_of.get(a)).then_with(|| a.cmp(b)));
    }
    // Cyclic leftovers append deterministically.
    for community in &detected {
        if !order.contains(&community.id) {
            order.push(community.id);
        }
    }
    (detected, order, weights)
}

/// Community-level dependency DAG ordered topologically (sources first),
/// emitted as ranked subgraphs in a `flowchart TD`.
fn layered(graph: &Graph, max_nodes: usize) -> String {
    let (detected, order, weights) = layer_order(graph);
    if detected.is_empty() {
        return "flowchart TD\n    empty[\"no communities detected\"]\n".to_string();
    }
    let degree = degree_map(graph);

    let mut out = String::from("flowchart TD\n");
    let mut emitted = 0usize;
    for &comm_id in order.iter().take(15) {
        let Some(community) = detected.iter().find(|c| c.id == comm_id) else {
            continue;
        };
        let mut members: Vec<&Node> = community
            .members
            .iter()
            .filter_map(|id| graph.node(id))
            .filter(|n| participates(n.kind))
            .collect();
        if members.is_empty() {
            continue;
        }
        sort_by_importance(&mut members, &degree);
        out.push_str(&format!(
            "    subgraph L{}[\"{}\"]\n",
            comm_id,
            community.label.replace('"', "'")
        ));
        for (i, node) in members.iter().take(40).enumerate() {
            out.push_str(&format!("        l{}n{i}[\"{}\"]\n", comm_id, label(node)));
            emitted += 1;
            if emitted >= max_nodes {
                break;
            }
        }
        out.push_str("    end\n");
        if emitted >= max_nodes {
            break;
        }
    }
    // Inter-community edges (aggregated counts).
    for ((a, b), count) in weights.iter().take(200) {
        out.push_str(&format!("    \"c{a}\" -->|\"{count}\"| \"c{b}\"\n"));
    }
    // Invisible anchors so the aggregated edges render.
    for community in &detected {
        if weights
            .keys()
            .any(|(a, b)| *a == community.id || *b == community.id)
        {
            out.push_str(&format!(
                "    \"c{}\"((\"{}\"))\n",
                community.id,
                community.label.replace('"', "'")
            ));
        }
    }
    out
}

// ── lifecycle ────────────────────────────────────────────────────────────

/// `stateDiagram-v2` over a symbol's call/reference neighbourhood —
/// states are symbols, transitions are semantic edges.
fn lifecycle(
    graph: &Graph,
    selector: Option<&str>,
    path: &Path,
    max_nodes: usize,
) -> Result<String> {
    let nodes = select_nodes(graph, selector, path, max_nodes)?;
    let ids: BTreeSet<String> = nodes.iter().map(|n| n.id.clone()).collect();
    const KINDS: &[EdgeKind] = &[
        EdgeKind::Calls,
        EdgeKind::Imports,
        EdgeKind::References,
        EdgeKind::UsesType,
        EdgeKind::Inherits,
        EdgeKind::Implements,
        EdgeKind::DependsOn,
    ];
    let mut out = String::from("stateDiagram-v2\n    direction LR\n");
    let mut id_of: HashMap<String, String> = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        let sid = format!("s{i}");
        id_of.insert(node.id.clone(), sid.clone());
        out.push_str(&format!(
            "    state \"{}\" as {}\n",
            label(node).replace('"', "'"),
            sid
        ));
    }
    let mut seen: BTreeSet<(String, String, &str)> = BTreeSet::new();
    for edge in graph.edges() {
        if !KINDS.contains(&edge.kind) || !ids.contains(&edge.source) || !ids.contains(&edge.target)
        {
            continue;
        }
        if seen.insert((edge.source.clone(), edge.target.clone(), edge.kind.as_str())) {
            out.push_str(&format!(
                "    {} --> {} : {}\n",
                id_of[&edge.source],
                id_of[&edge.target],
                edge.kind.as_str()
            ));
        }
    }
    Ok(out)
}

// ── workflow ─────────────────────────────────────────────────────────────

/// `flowchart LR` pipeline: communities as numbered stages in
/// dependency order, members inside each stage subgraph.
fn workflow(graph: &Graph, max_nodes: usize) -> String {
    let (detected, order, weights) = layer_order(graph);
    if detected.is_empty() {
        return "flowchart LR\n    empty[\"no communities detected\"]\n".to_string();
    }
    let degree = degree_map(graph);
    let mut out = String::from("flowchart LR\n");
    let mut emitted = 0usize;
    let mut stage_of: HashMap<usize, usize> = HashMap::new();
    let mut stage_count = 0usize;
    for &comm_id in order.iter().take(12) {
        let Some(community) = detected.iter().find(|c| c.id == comm_id) else {
            continue;
        };
        let mut members: Vec<&Node> = community
            .members
            .iter()
            .filter_map(|id| graph.node(id))
            .filter(|n| participates(n.kind))
            .collect();
        if members.is_empty() {
            continue;
        }
        sort_by_importance(&mut members, &degree);
        stage_of.insert(comm_id, stage_count);
        stage_count += 1;
        out.push_str(&format!(
            "    subgraph S{}[\"{} {} · {}\"]\n",
            stage_count,
            stage_count,
            community.label.replace('"', "'"),
            community.size
        ));
        for (i, node) in members.iter().take(40).enumerate() {
            out.push_str(&format!(
                "        s{}n{i}[\"{}\"]\n",
                stage_count,
                label(node)
            ));
            emitted += 1;
            if emitted >= max_nodes {
                break;
            }
        }
        out.push_str("    end\n");
        if emitted >= max_nodes {
            break;
        }
    }
    // Inter-stage flows: representative member of each community pair.
    // `s{stage}n0` exists whenever the stage emitted members.
    let reps: HashMap<usize, String> = stage_of
        .values()
        .map(|stage| (*stage, format!("s{stage}n0")))
        .collect();
    for ((a, b), count) in weights.iter().take(120) {
        let (Some(&sa), Some(&sb)) = (stage_of.get(a), stage_of.get(b)) else {
            continue;
        };
        if let (Some(ra), Some(rb)) = (reps.get(&sa), reps.get(&sb)) {
            out.push_str(&format!("    {ra} -->|\"{count}\"| {rb}\n"));
        }
    }
    out
}

// ── sequence ─────────────────────────────────────────────────────────────

/// `sequenceDiagram` of the longest call path reachable from a source —
/// the SYMBOL selector, or the highest-degree symbol when unscoped.
fn diagram_sequence(graph: &Graph, selector: Option<&str>, path: &Path) -> Result<String> {
    let _ = path;
    let source = match selector {
        Some(selector) => resolve_target(graph, selector)?,
        None => {
            // Prefer the node with the most outgoing call edges, then
            // total degree — a source with no calls can't start a chain.
            let mut out_calls: HashMap<&str, usize> = HashMap::new();
            let mut degree: HashMap<&str, usize> = HashMap::new();
            for edge in graph.edges() {
                *degree.entry(edge.source.as_str()).or_default() += 1;
                *degree.entry(edge.target.as_str()).or_default() += 1;
                if edge.kind == EdgeKind::Calls {
                    *out_calls.entry(edge.source.as_str()).or_default() += 1;
                }
            }
            graph
                .nodes()
                .iter()
                .filter(|node| participates(node.kind))
                .filter(|node| out_calls.get(node.id.as_str()).copied().unwrap_or(0) > 0)
                .max_by(|a, b| {
                    out_calls
                        .get(a.id.as_str())
                        .copied()
                        .unwrap_or(0)
                        .cmp(&out_calls.get(b.id.as_str()).copied().unwrap_or(0))
                        .then_with(|| {
                            degree
                                .get(b.id.as_str())
                                .copied()
                                .unwrap_or(0)
                                .cmp(&degree.get(a.id.as_str()).copied().unwrap_or(0))
                        })
                        .then_with(|| b.id.cmp(&a.id))
                })
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("no renderable nodes"))?
        }
    };
    // Bounded BFS over call edges to find the farthest reachable node.
    const MAX_STEPS: usize = 14;
    let limit = MAX_STEPS;
    let mut dist: HashMap<String, usize> = HashMap::from([(source.id.clone(), 0)]);
    let mut queue = std::collections::VecDeque::from([source.id.clone()]);
    let mut farthest = source.id.clone();
    let mut farthest_depth = 0usize;
    while let Some(current) = queue.pop_front() {
        let depth = dist[&current];
        if depth >= limit {
            continue;
        }
        let mut targets: Vec<&str> = graph
            .out_edges(&current)
            .iter()
            .filter(|edge| edge.kind == EdgeKind::Calls)
            .map(|edge| edge.target.as_str())
            .collect();
        targets.sort_unstable();
        targets.dedup();
        for target in targets {
            if dist.contains_key(target) {
                continue;
            }
            dist.insert(target.to_string(), depth + 1);
            if depth + 1 > farthest_depth
                || (depth + 1 == farthest_depth && target < farthest.as_str())
            {
                farthest_depth = depth + 1;
                farthest = target.to_string();
            }
            queue.push_back(target.to_string());
        }
    }
    if farthest == source.id {
        bail!("no call path found from `{}`", source.name);
    }
    let query = Query::new(graph);
    let options = QueryOptions {
        max_depth: farthest_depth.max(1),
        max_results: usize::MAX,
        ..QueryOptions::default()
    };
    let result = query.path(&source.id, &farthest, &options);
    if !result.found {
        bail!(
            "no call path found from `{}` to `{}`",
            source.name,
            farthest
        );
    }
    let mut aliases: Vec<String> = Vec::new();
    let mut alias_of: HashMap<String, String> = HashMap::new();
    for node in &result.nodes {
        let alias = format!("N{}", aliases.len() + 1);
        aliases.push(format!(
            "participant {alias} as {}",
            label(node).replace('"', "'")
        ));
        alias_of.insert(node.id.clone(), alias);
    }
    let mut out = String::from("sequenceDiagram\n");
    for alias in aliases {
        out.push_str(&format!("    {alias}\n"));
    }
    for (i, edge) in result.edges.iter().enumerate() {
        let src = result.nodes[i].id.as_str();
        let dst = result.nodes[i + 1].id.as_str();
        let (a, b) = (
            alias_of.get(src).cloned().unwrap_or_default(),
            alias_of.get(dst).cloned().unwrap_or_default(),
        );
        out.push_str(&format!(
            "    {a}->>{b}: {}\n",
            edge.kind.as_str().replace('_', " ")
        ));
    }
    Ok(out)
}

// ── architecture ────────────────────────────────────────────────────────

/// `flowchart LR` architecture bands: top-level directory groups as
/// swimlanes with member symbols inside.
fn architecture(
    graph: &Graph,
    selector: Option<&str>,
    path: &Path,
    max_nodes: usize,
) -> Result<String> {
    let nodes = select_nodes(graph, selector, path, max_nodes)?;
    let ids: BTreeSet<String> = nodes.iter().map(|n| n.id.clone()).collect();

    let band_of = |node: &Node| -> String {
        node.file
            .as_deref()
            .and_then(|f| f.split('/').next())
            .filter(|s| !s.is_empty())
            .unwrap_or("root")
            .to_string()
    };
    let mut bands: BTreeMap<String, Vec<&Node>> = BTreeMap::new();
    for node in &nodes {
        bands.entry(band_of(node)).or_default().push(node);
    }
    let mut band_list: Vec<(String, Vec<&Node>)> = bands.into_iter().collect();
    band_list.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));

    let mut id_of: HashMap<String, String> = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        id_of.insert(node.id.clone(), format!("a{i}"));
    }

    let mut out = String::from("flowchart LR\n");
    let mut emitted = 0usize;
    for (band_idx, (band_name, members)) in band_list.iter().take(12).enumerate() {
        out.push_str(&format!(
            "    subgraph B{band_idx}[\"{} · {}\"]\n",
            band_name.replace('"', "'"),
            members.len()
        ));
        for node in members.iter().take(40) {
            out.push_str(&format!(
                "        {}[\"{}\"]\n",
                id_of[&node.id],
                label(node)
            ));
            emitted += 1;
        }
        out.push_str("    end\n");
        if emitted >= max_nodes {
            break;
        }
    }
    for ((source, target), kinds) in edge_labels(graph, &ids).into_iter().take(200) {
        let (Some(a), Some(b)) = (id_of.get(&source), id_of.get(&target)) else {
            continue;
        };
        let mut kinds: Vec<&str> = kinds.into_iter().collect();
        kinds.sort_unstable();
        out.push_str(&format!("    {a} -->|\"{}\"| {b}\n", kinds.join(", ")));
    }
    Ok(out)
}
