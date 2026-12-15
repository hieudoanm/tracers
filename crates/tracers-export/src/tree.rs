//! Collapsible tree view of the `contains` hierarchy, exported as a
//! self-contained HTML file (D3 v7, same CDN pattern as `graph.html`).
//!
//! The force-directed explorer shows how symbols relate; this view shows how
//! the repository is *organized* — files, modules, packages and the symbols
//! they contain.

use std::collections::BTreeMap;

use crate::graphml::kind_color_name;
use tracers_core::edge::EdgeKind;
use tracers_core::graph::Graph;

/// Export the containment hierarchy as a standalone HTML page.
pub fn to_tree_html(graph: &Graph, title: &str) -> String {
    let forest = build_forest(graph);
    let data_json = serde_json::to_string(&forest).unwrap_or_else(|_| "[]".to_string());
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} — tracers tree</title>
<script src="https://unpkg.com/d3@7/dist/d3.min.js"></script>
<script>
if (typeof d3 === 'undefined') {{
    document.write('<script src="https://cdn.jsdelivr.net/npm/d3@7/dist/d3.min.js"><\/script>');
}}
</script>
<style>
  * {{ box-sizing: border-box; }}
  html, body {{ margin: 0; height: 100%; background: #0b1020; color: #e2e8f0;
    font: 13px/1.5 -apple-system, "Segoe UI", sans-serif; overflow: hidden; }}
  #topbar {{ position: fixed; top: 0; left: 0; right: 0; z-index: 10;
    display: flex; align-items: center; gap: 10px; padding: 10px 16px;
    background: rgba(15,23,42,.85); backdrop-filter: blur(12px);
    border-bottom: 1px solid #1e293b; }}
  #topbar h1 {{ font-size: 14px; font-weight: 600; margin: 0; color: #f1f5f9; }}
  #topbar .stat {{ color: #64748b; font-size: 12px; }}
  .tbtn {{ background: #1e293b; color: #cbd5e1; border: 1px solid #334155;
    border-radius: 6px; padding: 4px 10px; font-size: 12px; cursor: pointer; }}
  .tbtn:hover {{ background: #334155; }}
  #search {{ margin-left: auto; background: #0f172a; border: 1px solid #334155;
    border-radius: 6px; color: #e2e8f0; padding: 4px 10px; font-size: 12px; width: 220px; }}
  #canvas {{ position: fixed; inset: 0; width: 100%; height: 100%; }}
  .node circle {{ stroke-width: 1.5; }}
  .node text {{ fill: #cbd5e1; font-size: 11px; }}
  .node.dim text, .node.dim circle {{ opacity: .25; }}
  .link {{ fill: none; stroke: #334155; stroke-width: 1.2; }}
</style>
</head>
<body>
<div id="topbar">
  <h1>{title}</h1>
  <span class="stat" id="stat">—</span>
  <button class="tbtn" id="expandAll">Expand all</button>
  <button class="tbtn" id="collapseAll">Collapse all</button>
  <button class="tbtn" id="reset">Reset view</button>
  <input id="search" type="text" placeholder="Filter by name or path…">
</div>
<svg id="canvas"></svg>
<script>
const TREE = {data_json};

const svg = d3.select('#canvas');
const g = svg.append('g');
const zoom = d3.zoom().scaleExtent([0.05, 4]).on('zoom', (e) => g.attr('transform', e.transform));
svg.call(zoom);

const root = d3.hierarchy({{name: 'tracers', children: TREE}}, d => d.children);

// Start collapsed below the file level: files hold the bulk of symbol
// children, and rendering every symbol at once is unreadable on large repos.
// Never collapse the synthetic root itself (it has one child per bucket).
root.each(d => {{
  if (d !== root && d.children && (d.data.kind === 'file' || d.children.length > 40)) {{
    d._children = d.children;
    d.children = null;
  }}
}});

const NODE_W = 190, NODE_H = 26, ROW = 34;
const treeLayout = d3.tree().nodeSize([NODE_W, ROW]);

function colorOf(d) {{
  return d.data.color || '#8b5cf6';
}}

let searchTerm = '';
function matches(d) {{
  if (!searchTerm) return true;
  const t = searchTerm.toLowerCase();
  return (d.data.name || '').toLowerCase().includes(t)
      || (d.data.file || '').toLowerCase().includes(t)
      || (d.data.id || '').toLowerCase().includes(t);
}}

function render() {{
  if (searchTerm) {{
    // Undo any pruning from the previous keystroke so new matches anywhere
    // in the tree are reachable again.
    root.each(d => {{
      if (d._searchChildren) {{ d.children = d._searchChildren; d._searchChildren = null; }}
      if (d._pruned && d._children) {{
        d.children = d._children; d._children = null; d._pruned = false;
      }}
    }});
    // Expand collapsed nodes so matches inside them are reachable, mark
    // matches + ancestors, then prune the layout to match paths only.
    root.each(d => {{
      if (!d.children && d._children) {{
        d.children = d._children; d._children = null; d._autoOpen = true;
      }}
      d._match = matches(d);
    }});
    root.each(d => {{
      if (d._match) {{
        let p = d.parent;
        while (p) {{ p._match = true; p = p.parent; }}
      }}
    }});
    const all = root.descendants().sort((a, b) => b.depth - a.depth);
    for (const d of all) {{
      if (!d.children || !d.children.length) continue;
      if (d._match) {{
        d._searchChildren = d.children;
        d.children = d.children.filter(c => c._match);
      }} else {{
        d._children = d.children; d.children = null; d._pruned = true;
      }}
    }}
  }} else {{
    // Restore the pre-search collapse state (reverse of the pruning above).
    root.each(d => {{
      if (d._searchChildren) {{ d.children = d._searchChildren; d._searchChildren = null; }}
      if (d._pruned && d._children) {{
        d.children = d._children; d._children = null; d._pruned = false;
      }}
      if (d._autoOpen && d.children) {{
        d._children = d.children; d.children = null; d._autoOpen = false;
      }}
      d._match = undefined;
    }});
  }}
  treeLayout(root);

  const nodes = root.descendants().filter(d => d._match !== false || !searchTerm);
  const links = root.links().filter(l =>
    (l.target._match !== false || !searchTerm) && (l.source._match !== false || !searchTerm));

  const link = g.selectAll('path.link').data(links, d => d.target.data.id || '');
  link.exit().remove();
  const linkEnter = link.enter().append('path').attr('class', 'link');
  linkEnter.merge(link).attr('d', d3.linkVertical()
      .x(d => d.x).y(d => d.y));

  const node = g.selectAll('g.node').data(nodes, d => d.data.id || '');
  node.exit().remove();
  const enter = node.enter().append('g')
      .attr('class', 'node')
      .attr('transform', d => `translate(${{d.x}},${{d.y}})`)
      .on('click', (e, d) => {{
        if (d.children || d._children) {{
          if (d.children) {{ d._children = d.children; d.children = null; }}
          else {{ d.children = d._children; d._children = null; }}
          render();
        }}
      }});
  enter.append('circle')
      .attr('r', d => d.children || d._children ? 5.5 : 3.5)
      .attr('fill', colorOf)
      .attr('stroke', '#0b1020');
  enter.append('text')
      .attr('dy', '0.32em')
      .attr('x', d => (d.children || d._children ? 9 : 7))
      .text(d => d.data.name + (d.data.file && d.data.kind !== 'file' ? `  ·  ${{d.data.file}}` : ''));
  node.merge(enter).attr('transform', d => `translate(${{d.x}},${{d.y}})`)
      .classed('dim', d => searchTerm && d._match === false);

  // Fit content into view on first render and whenever the search filter
  // changes (the visible subtree changes shape completely).
  const searchChanged = render._lastSearch !== searchTerm;
  render._lastSearch = searchTerm;
  if (!render._fitted || searchChanged) {{
    render._fitted = true;
    const bounds = g.node().getBBox();
    const w = svg.node().clientWidth, h = svg.node().clientHeight;
    const k = Math.min(1.4, Math.max(0.05,
      Math.min(w / (bounds.width + 80), h / (bounds.height + 80))));
    const tx = (w - bounds.width * k) / 2 - bounds.x * k;
    const ty = (h - bounds.height * k) / 2 - bounds.y * k;
    svg.transition().duration(400).call(zoom.transform,
      d3.zoomIdentity.translate(tx, ty).scale(k));
  }}
}}

function setAll(open) {{
  root.each(d => {{
    if (d.children) {{
      if (!open) {{ d._children = d.children; d.children = null; }}
      else if (d._children) {{ d.children = d._children; d._children = null; }}
    }}
  }});
  render();
}}

document.getElementById('expandAll').onclick = () => setAll(true);
document.getElementById('collapseAll').onclick = () => setAll(false);
document.getElementById('reset').onclick = () => {{
  searchTerm = '';
  document.getElementById('search').value = '';
  svg.transition().duration(400).call(zoom.transform, d3.zoomIdentity);
  render();
}};
document.getElementById('search').addEventListener('input', e => {{
  searchTerm = e.target.value.trim();
  render();
}});

render();
document.getElementById('stat').textContent =
  `${{TREE.reduce((n, c) => n + countNodes(c), 0)}} nodes`;
function countNodes(n) {{ return 1 + (n.children || []).reduce((a, c) => a + countNodes(c), 0); }}
</script>
</body>
</html>"#,
        title = html_escape(title),
        data_json = data_json,
    )
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Build the containment forest. Roots are nodes nothing contains; orphans
/// (no `contains` edges at all) are grouped under synthetic buckets so every
/// node is reachable.
fn build_forest(graph: &Graph) -> Vec<serde_json::Value> {
    // children: container id -> member ids (contains edges, container=source).
    let mut children_of: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut has_parent: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut edge_list: Vec<_> = graph.edges().iter().collect();
    edge_list.sort_by(|a, b| a.source.cmp(&b.source).then(a.target.cmp(&b.target)));
    for edge in edge_list {
        if edge.kind != EdgeKind::Contains {
            continue;
        }
        children_of
            .entry(edge.source.clone())
            .or_default()
            .push(edge.target.clone());
        has_parent.insert(edge.target.clone());
    }
    for members in children_of.values_mut() {
        members.sort();
        members.dedup();
    }

    let mut nodes: BTreeMap<String, &tracers_core::node::Node> = BTreeMap::new();
    for node in graph.nodes() {
        nodes.insert(node.id.clone(), node);
    }

    // Roots: nodes that are never a `contains` target. Structural kinds
    // (repository/package/module/file) stay top-level; childless leaves of
    // any other kind (external symbols, frameworks, unresolved pseudo-nodes)
    // are grouped into per-kind buckets so the forest isn't thousands of
    // flat rows. Sort for determinism.
    const STRUCTURAL: &[&str] = &["repository", "package", "module", "file"];
    let mut roots: Vec<String> = Vec::new();
    let mut buckets: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut bucketed: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for id in nodes.keys() {
        if has_parent.contains(id) {
            continue;
        }
        let kind = nodes
            .get(id)
            .map(|n| n.kind.as_str().to_string())
            .unwrap_or_else(|| "unknown".to_string());
        if STRUCTURAL.contains(&kind.as_str()) || children_of.contains_key(id) {
            roots.push(id.clone());
        } else {
            bucketed.insert(id.clone());
            buckets.entry(kind).or_default().push(id.clone());
        }
    }
    roots.sort();

    let mut forest: Vec<serde_json::Value> = roots
        .iter()
        .map(|id| emit_node(id, &nodes, &children_of))
        .collect();

    for (kind, members) in buckets {
        let mut members = members;
        members.sort();
        let label = format!("{} ({} nodes)", kind.replace('_', " "), members.len());
        let mut bucket = serde_json::Map::new();
        bucket.insert("id".into(), format!("__bucket:{kind}").into());
        bucket.insert("name".into(), label.into());
        bucket.insert("kind".into(), "unknown".into());
        bucket.insert("color".into(), "#64748b".into());
        bucket.insert(
            "children".into(),
            members
                .iter()
                .map(|id| emit_node(id, &nodes, &children_of))
                .collect::<Vec<_>>()
                .into(),
        );
        forest.push(serde_json::Value::Object(bucket));
    }

    // Orphans: nodes unreachable from any root (cycles in contains or nodes
    // only referenced by edges we don't traverse). Attach under "Other".
    let mut reachable = std::collections::BTreeSet::new();
    fn mark(
        id: &str,
        children_of: &BTreeMap<String, Vec<String>>,
        seen: &mut std::collections::BTreeSet<String>,
    ) {
        if !seen.insert(id.to_string()) {
            return;
        }
        if let Some(kids) = children_of.get(id) {
            for kid in kids {
                mark(kid, children_of, seen);
            }
        }
    }
    for id in &roots {
        mark(id, &children_of, &mut reachable);
    }
    let orphans: Vec<&String> = nodes
        .keys()
        .filter(|id| !reachable.contains(*id) && !bucketed.contains(*id))
        .collect();
    if !orphans.is_empty() {
        let children: Vec<serde_json::Value> = orphans
            .iter()
            .map(|id| emit_node(id, &nodes, &children_of))
            .collect();
        let mut bucket = serde_json::Map::new();
        bucket.insert("id".into(), "__orphans".into());
        bucket.insert("name".into(), "Other (no containment)".into());
        bucket.insert("kind".into(), "unknown".into());
        bucket.insert("color".into(), "#64748b".into());
        bucket.insert("children".into(), children.into());
        forest.push(serde_json::Value::Object(bucket));
    }
    forest
}

fn emit_node(
    id: &str,
    nodes: &BTreeMap<String, &tracers_core::node::Node>,
    children_of: &BTreeMap<String, Vec<String>>,
) -> serde_json::Value {
    let node = nodes.get(id);
    let mut obj = serde_json::Map::new();
    obj.insert("id".into(), id.into());
    obj.insert(
        "name".into(),
        node.map(|n| n.name.clone())
            .unwrap_or_else(|| id.into())
            .into(),
    );
    obj.insert(
        "kind".into(),
        node.map(|n| n.kind.as_str().to_string())
            .unwrap_or_else(|| "unknown".into())
            .into(),
    );
    if let Some(n) = node {
        if let Some(file) = &n.file {
            obj.insert("file".into(), file.clone().into());
        }
    }
    if let Some(color) = node.map(|n| kind_color_name(&n.kind)) {
        obj.insert("color".into(), color.into());
    }
    if let Some(kids) = children_of.get(id) {
        let children: Vec<serde_json::Value> = kids
            .iter()
            .map(|k| emit_node(k, nodes, children_of))
            .collect();
        if !children.is_empty() {
            obj.insert("children".into(), children.into());
        }
    }
    serde_json::Value::Object(obj)
}
