//! Obsidian-style wiki export: one Markdown page per node plus an index,
//! with standard Markdown links between connected symbols (render in Obsidian and docsify).
//!
//! Pages are deterministic: filenames derive from node names plus a stable
//! hash of the canonical ID, so identical graphs produce identical trees.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use tracers_core::edge::EdgeKind;
use tracers_core::graph::{Graph, communities, metrics};
use tracers_core::node::{Node, NodeKind};

/// Result of a wiki export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WikiStats {
    pub pages: usize,
}

/// Write the wiki into `out_dir` (created if needed). Returns page count.
pub fn write_wiki(
    graph: &Graph,
    repository_name: &str,
    out_dir: &Path,
    docsify: bool,
) -> std::io::Result<WikiStats> {
    let nodes_dir = out_dir.join("nodes");
    std::fs::create_dir_all(&nodes_dir)?;

    let detected = communities::detect(graph);
    let mut community_of: BTreeMap<String, usize> = BTreeMap::new();
    for community in &detected {
        for member in &community.members {
            community_of.insert(member.clone(), community.id);
        }
    }

    // Assign every node a page slug. Repository root is represented by
    // index.md itself.
    let mut slug_of: BTreeMap<String, String> = BTreeMap::new();
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut ordered: Vec<&Node> = graph.nodes().iter().collect();
    ordered.sort_by(|a, b| a.id.cmp(&b.id));
    for node in &ordered {
        if node.kind == NodeKind::Repository {
            continue;
        }
        let mut slug = slugify(&node.name);
        if slug.is_empty() {
            slug = "node".to_string();
        }
        if used.contains(&slug) {
            slug = format!("{}-{}", slug, short_hash(&node.id));
        }
        // Extremely defensive: hash collisions across different names.
        while used.contains(&slug) {
            slug = format!("{}-{}", slug, short_hash(&node.id));
        }
        used.insert(slug.clone());
        slug_of.insert(node.id.clone(), slug);
    }

    let link = |id: &str| -> Option<String> { slug_of.get(id).map(|s| format!("nodes/{s}.md")) };

    // ── Per-node pages ─────────────────────────────────────────────
    let mut pages = 0usize;
    for node in &ordered {
        if node.kind == NodeKind::Repository {
            continue;
        }
        let slug = slug_of[&node.id].clone();
        let mut page = String::new();
        let _ = writeln!(page, "---");
        let _ = writeln!(page, "id: {}", node.id);
        let _ = writeln!(page, "kind: {}", node.kind.as_str());
        if let Some(file) = &node.file {
            let _ = writeln!(page, "file: {file}");
        }
        if let Some(community) = community_of.get(&node.id) {
            let _ = writeln!(page, "community: {community}");
        }
        let _ = writeln!(page, "---");
        let _ = writeln!(page);
        let _ = writeln!(page, "# {}", md_escape(&node.name));
        let _ = writeln!(page);
        let _ = writeln!(page, "`{}` · {}", node.kind.as_str(), node.id);
        if let Some(file) = &node.file {
            let location = match &node.range {
                Some(range) => format!("`{file}:{}`", range.start.line),
                None => format!("`{file}`"),
            };
            let _ = writeln!(page, "Location: {location}");
        }
        if let Some(signature) = &node.signature {
            let _ = writeln!(page, "Signature: `{}`", md_escape(signature));
        }
        let _ = writeln!(page);

        // Outgoing relationships.
        let mut out_edges: Vec<_> = graph.out_edges(&node.id);
        out_edges.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.target.cmp(&b.target)));
        if !out_edges.is_empty() {
            let _ = writeln!(page, "## Relationships");
            let _ = writeln!(page);
            write_edge_section(&mut page, graph, &out_edges, "out", &link);
            let _ = writeln!(page);
        }

        // Backlinks: nodes with edges into this one.
        let mut in_edges: Vec<_> = graph.in_edges(&node.id);
        in_edges.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.source.cmp(&b.source)));
        if !in_edges.is_empty() {
            let _ = writeln!(page, "## Referenced by");
            let _ = writeln!(page);
            write_edge_section(&mut page, graph, &in_edges, "in", &link);
            let _ = writeln!(page);
        }

        std::fs::write(nodes_dir.join(format!("{slug}.md")), page)?;
        pages += 1;
    }

    // ── index.md ───────────────────────────────────────────────────
    let index = render_index(graph, repository_name, &detected, &community_of, &slug_of);
    std::fs::write(out_dir.join("index.md"), index)?;

    if docsify {
        write_docsify(
            out_dir,
            repository_name,
            graph,
            &detected,
            &community_of,
            &slug_of,
        )?;
    }

    Ok(WikiStats { pages })
}

#[allow(clippy::too_many_arguments)]
fn write_edge_section(
    page: &mut String,
    graph: &Graph,
    edges: &[&tracers_core::edge::Edge],
    direction: &str,
    link: &dyn Fn(&str) -> Option<String>,
) {
    const MAX: usize = 60;
    let mut last_kind: Option<EdgeKind> = None;
    for edge in edges.iter().take(MAX) {
        if last_kind != Some(edge.kind) {
            if last_kind.is_some() {
                let _ = writeln!(page);
            }
            let _ = writeln!(page, "**{}**", edge.kind.as_str());
            last_kind = Some(edge.kind);
        }
        let other_id = if direction == "out" {
            &edge.target
        } else {
            &edge.source
        };
        let Some(other) = graph.node(other_id) else {
            continue;
        };
        let target = match link(other_id) {
            Some(path) => format!("[{}]({})", other.name, path),
            None => format!("`{}`", other.name),
        };
        let status = if edge.status == tracers_core::edge::ResolutionStatus::ResolvedInternal {
            String::new()
        } else {
            format!(" ({})", edge.status.as_str())
        };
        let _ = writeln!(page, "- {target}{status}");
    }
    if edges.len() > MAX {
        let _ = writeln!(page, "- … {} more", edges.len() - MAX);
    }
}

fn render_index(
    graph: &Graph,
    repository_name: &str,
    communities: &[communities::Community],
    community_of: &BTreeMap<String, usize>,
    slug_of: &BTreeMap<String, String>,
) -> String {
    let stats = graph.stats(&[]);
    let mut out = String::new();
    let _ = writeln!(out, "# {repository_name}");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "{} nodes · {} edges · {} files — generated by `tracers wiki`.",
        stats.nodes, stats.edges, stats.files
    );
    let _ = writeln!(out);

    if !communities.is_empty() {
        let _ = writeln!(out, "## Communities");
        let _ = writeln!(out);
        for community in communities.iter().take(30) {
            let _ = writeln!(
                out,
                "- **#{} {}** — {} nodes",
                community.id, community.label, community.size
            );
        }
        if communities.len() > 30 {
            let _ = writeln!(out, "- … {} more", communities.len() - 30);
        }
        let _ = writeln!(out);
    }

    // Top hubs.
    let hubs = metrics::top_hubs(graph);
    if !hubs.is_empty() {
        let _ = writeln!(out, "## God nodes");
        let _ = writeln!(out);
        let _ = writeln!(out, "| Symbol | Kind | Degree | In | Out |");
        let _ = writeln!(out, "| --- | --- | --- | --- | --- |");
        for hub in hubs.iter().take(20) {
            let link = slug_of
                .get(&hub.id)
                .map(|s| format!("[{}](nodes/{s}.md)", hub.name))
                .unwrap_or_else(|| format!("`{}`", hub.name));
            let _ = writeln!(
                out,
                "| {link} | {} | {} | {} | {} |",
                hub.kind.as_str(),
                hub.degree,
                hub.in_degree,
                hub.out_degree
            );
        }
        let _ = writeln!(out);
    }

    // File listing.
    let mut files: Vec<&Node> = graph
        .nodes()
        .iter()
        .filter(|n| n.kind == NodeKind::File)
        .collect();
    files.sort_by(|a, b| a.id.cmp(&b.id));
    if !files.is_empty() {
        let _ = writeln!(out, "## Files");
        let _ = writeln!(out);
        for file in files.iter().take(200) {
            let link = slug_of
                .get(&file.id)
                .map(|s| format!("[{}](nodes/{s}.md)", file.name))
                .unwrap_or_else(|| format!("`{}`", file.name));
            let _ = writeln!(out, "- {link}");
        }
        if files.len() > 200 {
            let _ = writeln!(out, "- … {} more files", files.len() - 200);
        }
        let _ = writeln!(out);
    }

    let _ = community_of;
    out
}

/// docsify bootstrap: `index.html` loads `index.md` as the homepage and
/// `_sidebar.md` provides navigation (top communities + their member pages).
fn write_docsify(
    out_dir: &Path,
    repository_name: &str,
    graph: &Graph,
    communities: &[communities::Community],
    community_of: &BTreeMap<String, usize>,
    slug_of: &BTreeMap<String, String>,
) -> std::io::Result<()> {
    let title = repository_name.replace('"', "'");
    let html = DOCSIFY_TEMPLATE.replace("__TITLE__", &title);
    std::fs::write(out_dir.join("index.html"), html)?;

    let mut sidebar = String::from("- [Home](index.md)\n");
    for community in communities.iter().take(30) {
        let _ = writeln!(
            sidebar,
            "- **{}** ({})",
            md_escape(&community.label),
            community.size
        );
        let mut members: Vec<&Node> = community
            .members
            .iter()
            .filter_map(|id| graph.node(id))
            .collect();
        members.sort_by(|a, b| a.id.cmp(&b.id));
        for member in members.iter().take(10) {
            if let Some(slug) = slug_of.get(&member.id) {
                let _ = writeln!(
                    sidebar,
                    "  - [{}](nodes/{slug}.md)",
                    md_escape(&member.name)
                );
            }
        }
        if members.len() > 10 {
            let _ = writeln!(sidebar, "  - … {} more", members.len() - 10);
        }
    }
    let _ = community_of;
    std::fs::write(out_dir.join("_sidebar.md"), sidebar)?;
    Ok(())
}

const DOCSIFY_TEMPLATE: &str = r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>__TITLE__ — tracers wiki</title>
<link rel="stylesheet" href="//cdn.jsdelivr.net/npm/docsify@4/lib/themes/vue.css">
</head>
<body>
<div id="app"></div>
<script>
window.$docsify = { name: "__TITLE__", loadSidebar: true, relativePath: true, subMaxLevel: 2 };
</script>
<script src="//cdn.jsdelivr.net/npm/docsify@4"></script>
</body>
</html>
"#;

fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = true;
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            last_dash = false;
        } else if !last_dash {
            slug.push('-');
            last_dash = true;
        }
    }
    slug.trim_matches('-').to_string()
}

/// Short stable hash (FNV-1a, 8 hex chars) for slug disambiguation.
fn short_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:08x}")
}

fn md_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('`', "\\`")
        .replace('[', "\\[")
        .replace(']', "\\]")
}
