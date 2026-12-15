//! Community-level callflow / architecture map.
//!
//! Aggregates semantic edges to the community partition detected by
//! [`tracers_core::graph::communities`] and renders a static, deterministic
//! SVG map plus ranked tables — the "which subsystem calls which" overview
//! that the symbol-level explorer can't show at a glance.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use tracers_core::edge::EdgeKind;
use tracers_core::graph::{Graph, communities};
use tracers_core::node::NodeKind;

/// Edge kinds aggregated into the callflow. Mirrors the community edge set
/// minus `depends_on`, which is package-level noise at this scale.
const CALLFLOW_EDGES: &[EdgeKind] = &[
    EdgeKind::Calls,
    EdgeKind::References,
    EdgeKind::UsesType,
    EdgeKind::Inherits,
    EdgeKind::Implements,
    EdgeKind::Imports,
    EdgeKind::Overrides,
];

/// Sentinel community id for nodes outside every detected community.
const UNCLUSTERED: usize = usize::MAX;

struct CommNode {
    id: usize,
    label: String,
    size: usize,
    member_ids: Vec<String>,
}

/// One aggregated directed edge between two communities.
struct CommEdge {
    source: usize,
    target: usize,
    kind: EdgeKind,
    count: usize,
}

/// Export the community callflow as a standalone HTML page.
pub fn to_callflow_html(graph: &Graph, title: &str) -> String {
    let detected = communities::detect(graph);

    let mut node_community: BTreeMap<String, usize> = BTreeMap::new();
    let mut comms: BTreeMap<usize, CommNode> = BTreeMap::new();
    for community in &detected {
        comms.insert(
            community.id,
            CommNode {
                id: community.id,
                label: community.label.clone(),
                size: community.size,
                member_ids: community.members.clone(),
            },
        );
        for member in &community.members {
            node_community.insert(member.clone(), community.id);
        }
    }

    // Aggregate edges between distinct communities.
    let mut edge_counts: BTreeMap<(usize, usize, EdgeKind), usize> = BTreeMap::new();
    for edge in graph.edges() {
        if !CALLFLOW_EDGES.contains(&edge.kind) {
            continue;
        }
        let source = node_community
            .get(&edge.source)
            .copied()
            .unwrap_or(UNCLUSTERED);
        let target = node_community
            .get(&edge.target)
            .copied()
            .unwrap_or(UNCLUSTERED);
        if source == target {
            continue;
        }
        *edge_counts.entry((source, target, edge.kind)).or_insert(0) += 1;
    }
    let mut comm_edges: Vec<CommEdge> = edge_counts
        .into_iter()
        .map(|((source, target, kind), count)| CommEdge {
            source,
            target,
            kind,
            count,
        })
        .collect();
    comm_edges.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.source.cmp(&b.source))
            .then_with(|| a.target.cmp(&b.target))
            .then_with(|| a.kind.cmp(&b.kind))
    });

    // Include the unclustered bucket only when it has edges or members.
    let unclustered_members: Vec<String> = graph
        .nodes()
        .iter()
        .filter(|n| {
            !matches!(
                n.kind,
                NodeKind::Repository | NodeKind::ExternalSymbol | NodeKind::Framework
            ) && !node_community.contains_key(&n.id)
        })
        .map(|n| n.id.clone())
        .collect();
    let has_unclustered_edges = comm_edges
        .iter()
        .any(|e| e.source == UNCLUSTERED || e.target == UNCLUSTERED);
    if !unclustered_members.is_empty() || has_unclustered_edges {
        comms.insert(
            UNCLUSTERED,
            CommNode {
                id: UNCLUSTERED,
                label: "Unclustered".to_string(),
                size: unclustered_members.len(),
                member_ids: unclustered_members,
            },
        );
    }

    // Deterministic layout: largest communities first, wrapped into columns.
    let mut ordered: Vec<&CommNode> = comms.values().collect();
    ordered.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.id.cmp(&b.id)));
    let columns = (ordered.len() as f64).sqrt().ceil() as usize;
    let cell_w = 210.0f64;
    let cell_h = 120.0f64;
    let mut pos: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
    for (index, comm) in ordered.iter().enumerate() {
        let col = index % columns;
        let row = index / columns;
        pos.insert(
            comm.id,
            (40.0 + col as f64 * cell_w, 40.0 + row as f64 * cell_h),
        );
    }
    let width = 80.0 + columns as f64 * cell_w;
    let height = 80.0 + ((ordered.len() as f64) / columns as f64).ceil() * cell_h;

    // ── SVG map ────────────────────────────────────────────────────
    let mut svg = String::new();
    // Edges first so nodes paint on top.
    for edge in &comm_edges {
        let (Some(&(sx, sy)), Some(&(tx, ty))) = (pos.get(&edge.source), pos.get(&edge.target))
        else {
            continue;
        };
        let (sx, sy, tx, ty) = (sx + 95.0, sy + 45.0, tx + 95.0, ty + 45.0);
        let mx = (sx + tx) / 2.0;
        let my = (sy + ty) / 2.0 - 30.0_f64.max((sx - tx).abs() * 0.15);
        let opacity = (0.25 + 0.5 * (edge.count as f64 / 20.0).min(1.0)).min(0.85);
        let _ = writeln!(
            svg,
            "  <path d=\"M {sx:.0} {sy:.0} Q {mx:.0} {my:.0} {tx:.0} {ty:.0}\" fill=\"none\" stroke=\"#64748b\" stroke-width=\"{:.1}\" opacity=\"{opacity:.2}\" marker-end=\"url(#arrow)\"/>",
            1.0 + (edge.count as f64 / 8.0).min(3.0),
        );
        let _ = writeln!(
            svg,
            "  <text x=\"{mx:.0}\" y=\"{my:.0}\" fill=\"#94a3b8\" font-size=\"10\" text-anchor=\"middle\">{}×{}</text>",
            edge.kind.as_str(),
            edge.count,
        );
    }
    for comm in &ordered {
        let Some(&(x, y)) = pos.get(&comm.id) else {
            continue;
        };
        let color = community_color(comm.id);
        let _ = writeln!(
            svg,
            "  <g><rect x=\"{x:.0}\" y=\"{y:.0}\" width=\"190\" height=\"90\" rx=\"8\" fill=\"#111827\" stroke=\"{color}\" stroke-width=\"1.5\"/>\
             <text x=\"{:.0}\" y=\"{:.0}\" fill=\"{color}\" font-size=\"12\" font-weight=\"600\">{}</text>\
             <text x=\"{:.0}\" y=\"{:.0}\" fill=\"#94a3b8\" font-size=\"10\">{} nodes · {} cross edges</text></g>",
            x + 10.0,
            y + 22.0,
            truncate(&comm.label, 24),
            x + 10.0,
            y + 42.0,
            comm.size,
            outgoing_count(&comm_edges, comm.id),
        );
    }

    // ── Tables ─────────────────────────────────────────────────────
    let mut table = String::new();
    table.push_str("<h2>Top cross-community edges</h2><table><thead><tr><th>From</th><th>To</th><th>Kind</th><th>Edges</th></tr></thead><tbody>");
    for edge in comm_edges.iter().take(25) {
        let _ = writeln!(
            table,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            comm_label(&comms, edge.source),
            comm_label(&comms, edge.target),
            edge.kind.as_str(),
            edge.count,
        );
    }
    table.push_str("</tbody></table>");

    let mut members = String::new();
    members.push_str("<h2>Communities</h2>");
    for comm in &ordered {
        if comm.id == UNCLUSTERED && comm.size == 0 {
            continue;
        }
        let _ = writeln!(
            members,
            "<h3><span style=\"color:{}\">●</span> {} <small>({} nodes)</small></h3><ul>",
            community_color(comm.id),
            html_escape(&comm.label),
            comm.size,
        );
        // Top members by degree, capped for readability.
        let mut member_nodes: Vec<_> = comm
            .member_ids
            .iter()
            .filter_map(|id| graph.node(id))
            .collect();
        member_nodes.sort_by(|a, b| {
            let da = graph.in_edges(&a.id).len() + graph.out_edges(&a.id).len();
            let db = graph.in_edges(&b.id).len() + graph.out_edges(&b.id).len();
            db.cmp(&da).then_with(|| a.id.cmp(&b.id))
        });
        for node in member_nodes.iter().take(8) {
            let file = node.file.as_deref().unwrap_or("");
            let _ = writeln!(
                members,
                "<li><code>{}</code> <span class=\"kind\">{}</span> <span class=\"file\">{}</span></li>",
                html_escape(&node.name),
                node.kind.as_str(),
                html_escape(file),
            );
        }
        if member_nodes.len() > 8 {
            let _ = writeln!(
                members,
                "<li><em>… {} more</em></li>",
                member_nodes.len() - 8
            );
        }
        members.push_str("</ul>");
    }

    format!(
        r##"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} — tracers callflow</title>
<style>
  body {{ margin:0; background:#0b1020; color:#e2e8f0;
    font:14px/1.6 -apple-system,"Segoe UI",sans-serif; }}
  header {{ padding:24px 32px 8px; }}
  h1 {{ font-size:20px; margin:0 0 4px; }}
  h2 {{ font-size:15px; margin:28px 0 8px; color:#cbd5e1; }}
  h3 {{ font-size:13px; margin:18px 0 6px; }}
  .sub {{ color:#64748b; font-size:13px; }}
  main {{ display:grid; grid-template-columns:minmax(0,1fr) 380px; gap:24px;
    padding:0 32px 40px; }}
  .map {{ background:#0f172a; border:1px solid #1e293b; border-radius:12px;
    padding:16px; overflow:auto; }}
  svg {{ display:block; }}
  table {{ border-collapse:collapse; width:100%; font-size:12px; }}
  th,td {{ text-align:left; padding:5px 8px; border-bottom:1px solid #1e293b; }}
  th {{ color:#64748b; font-weight:600; }}
  .kind {{ color:#64748b; font-size:11px; }}
  .file {{ color:#475569; font-size:11px; }}
  code {{ color:#a5b4fc; }}
  ul {{ margin:4px 0 12px; padding-left:18px; }}
  li {{ margin:2px 0; font-size:12px; }}
</style></head><body>
<header><h1>{title}</h1>
<div class="sub">Community callflow — {} communities, {} cross-community edge kinds aggregated from semantic edges.</div></header>
<main>
<div class="map"><svg viewBox="0 0 {width:.0} {height:.0}" width="{width:.0}" height="{height:.0}">
<defs><marker id="arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto">
<path d="M0,0 L8,4 L0,8 z" fill="#64748b"/></marker></defs>
{svg}</svg></div>
<div>{table}{members}</div>
</main></body></html>"##,
        detected.len(),
        comm_edges.len(),
        title = html_escape(title),
        width = width,
        height = height,
        svg = svg,
        table = table,
        members = members,
    )
}

fn outgoing_count(edges: &[CommEdge], comm: usize) -> usize {
    edges.iter().filter(|e| e.source == comm).count()
}

fn comm_label(comms: &BTreeMap<usize, CommNode>, id: usize) -> String {
    comms
        .get(&id)
        .map(|c| html_escape(&c.label))
        .unwrap_or_else(|| id.to_string())
}

/// Deterministic community colour — same golden-angle palette as the explorer.
fn community_color(id: usize) -> String {
    if id == UNCLUSTERED {
        return "#64748b".to_string();
    }
    let hue = (id as f64 * 137.508) % 360.0;
    format!("hsl({hue:.1}, 65%, 58%)")
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
