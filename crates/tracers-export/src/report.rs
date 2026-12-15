//! Markdown repository report — the `tracers report` output.
//!
//! Composes communities, hubs, hotspots, coupling, cycles and diagnostics
//! into a single deterministic document, in the spirit of graphify's
//! GRAPH_REPORT.md.

use std::fmt::Write as _;

use tracers_core::diagnostic::Diagnostic;
use tracers_core::edge::EdgeKind;
use tracers_core::graph::{Graph, communities, metrics};
use tracers_core::query::Query;

use crate::types::{FrameworkInfo, LanguageInfo};

const REPORT_COMMUNITIES: usize = 15;
const REPORT_HUBS: usize = 15;
const REPORT_HOTSPOTS: usize = 15;
const REPORT_COUPLING: usize = 15;
const REPORT_CYCLES: usize = 10;
const REPORT_ROOTS: usize = 10;

/// Render the full Markdown report for `graph`.
#[allow(clippy::too_many_arguments)]
pub fn to_markdown_report(
    graph: &Graph,
    repository_name: &str,
    repository_root: &str,
    diagnostics: &[Diagnostic],
    languages: &[LanguageInfo],
    frameworks: &[FrameworkInfo],
) -> String {
    let stats = graph.stats(diagnostics);
    let mut out = String::new();

    let _ = writeln!(out, "# Tracers report — {repository_name}");
    let _ = writeln!(out);
    let _ = writeln!(out, "- Root: `{repository_root}`");
    let _ = writeln!(out, "- Nodes: {}", stats.nodes);
    let _ = writeln!(out, "- Edges: {}", stats.edges);
    let _ = writeln!(out, "- Files: {}", stats.files);
    let _ = writeln!(out, "- Packages: {}", stats.packages);
    let _ = writeln!(out, "- Symbols: {}", stats.symbols);
    let _ = writeln!(out, "- Unresolved edges: {}", stats.unresolved_edges);
    let _ = writeln!(out, "- Diagnostics: {}", stats.diagnostics);
    let _ = writeln!(out);

    write_languages(&mut out, languages);
    write_frameworks(&mut out, frameworks);
    write_edge_breakdown(&mut out, &stats.by_edge_kind);
    write_communities(&mut out, graph);
    write_hubs(&mut out, graph);
    write_hotspots(&mut out, graph);
    write_coupling(&mut out, graph);
    write_cycles(&mut out, graph);
    write_entry_points(&mut out, graph);
    write_diagnostics(&mut out, diagnostics);

    out
}

fn write_languages(out: &mut String, languages: &[LanguageInfo]) {
    if languages.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Languages");
    let _ = writeln!(out);
    let _ = writeln!(out, "{} supported grammars enabled.", languages.len());
    let _ = writeln!(out);
}

fn write_frameworks(out: &mut String, frameworks: &[FrameworkInfo]) {
    if frameworks.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Frameworks");
    let _ = writeln!(out);
    let _ = writeln!(out, "| Framework | Family | Confidence | Version |");
    let _ = writeln!(out, "| --- | --- | --- | --- |");
    for fw in frameworks {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            fw.display_name,
            fw.family,
            fw.confidence,
            fw.version.as_deref().unwrap_or("—")
        );
    }
    let _ = writeln!(out);
}

fn write_edge_breakdown(
    out: &mut String,
    by_edge_kind: &std::collections::BTreeMap<String, usize>,
) {
    if by_edge_kind.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Edges by kind");
    let _ = writeln!(out);
    let _ = writeln!(out, "| Kind | Count |");
    let _ = writeln!(out, "| --- | --- |");
    for (kind, count) in by_edge_kind {
        let _ = writeln!(out, "| {kind} | {count} |");
    }
    let _ = writeln!(out);
}

fn write_communities(out: &mut String, graph: &Graph) {
    let communities = communities::detect(graph);
    if communities.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Communities ({} detected)", communities.len());
    let _ = writeln!(out);
    for community in communities.iter().take(REPORT_COMMUNITIES) {
        let files: std::collections::BTreeSet<&str> = community
            .members
            .iter()
            .filter_map(|id| graph.node(id))
            .filter_map(|n| n.file.as_deref())
            .collect();
        let _ = writeln!(
            out,
            "### #{} {} — {} nodes, {} files",
            community.id,
            community.label,
            community.size,
            files.len()
        );
        let mut members: Vec<&tracers_core::node::Node> = community
            .members
            .iter()
            .filter_map(|id| graph.node(id))
            .collect();
        members.sort_by(|a, b| {
            let da = graph.in_edges(&a.id).len() + graph.out_edges(&a.id).len();
            let db = graph.in_edges(&b.id).len() + graph.out_edges(&b.id).len();
            db.cmp(&da).then_with(|| a.id.cmp(&b.id))
        });
        let preview: Vec<String> = members
            .iter()
            .take(6)
            .map(|n| format!("`{}` ({})", n.name, n.kind.as_str()))
            .collect();
        let _ = writeln!(out, "{}", preview.join(", "));
        let _ = writeln!(out);
    }
    if communities.len() > REPORT_COMMUNITIES {
        let _ = writeln!(
            out,
            "_… {} more communities; run `tracers communities` for the full list._",
            communities.len() - REPORT_COMMUNITIES
        );
        let _ = writeln!(out);
    }
}

fn write_hubs(out: &mut String, graph: &Graph) {
    let hubs = metrics::top_hubs(graph);
    if hubs.is_empty() {
        return;
    }
    let _ = writeln!(out, "## God nodes (most connected)");
    let _ = writeln!(out);
    let _ = writeln!(out, "| Degree | In | Out | Symbol | Kind | Location |");
    let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- |");
    for hub in hubs.iter().take(REPORT_HUBS) {
        let location = match &hub.file {
            Some(file) => format!("`{file}`"),
            None => "—".to_string(),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | `{}` | {} | {} |",
            hub.degree,
            hub.in_degree,
            hub.out_degree,
            hub.name,
            hub.kind.as_str(),
            location
        );
    }
    let _ = writeln!(out);
}

fn write_hotspots(out: &mut String, graph: &Graph) {
    let hotspots = metrics::symbol_hotspots(graph);
    if hotspots.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Symbol hotspots");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "| Fan-in | Fan-out | Lines | Symbol | Kind | Location |"
    );
    let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- |");
    for h in hotspots.iter().take(REPORT_HOTSPOTS) {
        let location = h.file.as_deref().unwrap_or("—");
        let _ = writeln!(
            out,
            "| {} | {} | {} | `{}` | {} | `{}` |",
            h.fan_in,
            h.fan_out,
            h.lines,
            h.name,
            h.kind.as_str(),
            location
        );
    }
    let _ = writeln!(out);
}

fn write_coupling(out: &mut String, graph: &Graph) {
    let pairs = metrics::coupling_pairs(graph);
    if pairs.is_empty() {
        return;
    }
    let _ = writeln!(out, "## File coupling (top pairs)");
    let _ = writeln!(out);
    let _ = writeln!(out, "| Edges | From | To |");
    let _ = writeln!(out, "| --- | --- | --- |");
    for pair in pairs.iter().take(REPORT_COUPLING) {
        let _ = writeln!(
            out,
            "| {} | `{}` | `{}` |",
            pair.edges, pair.source_file, pair.target_file
        );
    }
    let _ = writeln!(out);
}

fn write_cycles(out: &mut String, graph: &Graph) {
    let query = Query::new(graph);
    let cycles = query.cycles(&[EdgeKind::DependsOn, EdgeKind::Imports]);
    if cycles.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Dependency cycles");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "{} cycle(s) found (first {} shown):",
        cycles.len(),
        REPORT_CYCLES
    );
    let _ = writeln!(out);
    for cycle in cycles.iter().take(REPORT_CYCLES) {
        let chain: Vec<String> = cycle.iter().map(|n| format!("`{}`", n.name)).collect();
        let mut line = chain.join(" → ");
        if let Some(first) = cycle.first() {
            line.push_str(&format!(" → `{}`", first.name));
        }
        let _ = writeln!(out, "- {line}");
    }
    let _ = writeln!(out);
}

fn write_entry_points(out: &mut String, graph: &Graph) {
    let query = Query::new(graph);
    let roots = query.no_incoming_calls();
    if roots.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Entry-point candidates");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Callable symbols with no incoming `calls` edges (first {}):",
        REPORT_ROOTS
    );
    let _ = writeln!(out);
    for node in roots.iter().take(REPORT_ROOTS) {
        let location = node
            .file
            .as_deref()
            .map(|f| format!(" — `{f}`"))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "- `{}` ({}){}",
            node.name,
            node.kind.as_str(),
            location
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "_Note: not a dead-code report — dynamic dispatch, reflection,\nexports, tests and callbacks can legitimately have no static caller._"
    );
    let _ = writeln!(out);
}

fn write_diagnostics(out: &mut String, diagnostics: &[Diagnostic]) {
    if diagnostics.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Diagnostics");
    let _ = writeln!(out);
    let _ = writeln!(out, "{} diagnostic(s):", diagnostics.len());
    let _ = writeln!(out);
    for d in diagnostics.iter().take(25) {
        let location = match (&d.file, &d.range) {
            (Some(file), Some(range)) => format!("`{file}:{}`", range.start.line),
            (Some(file), None) => format!("`{file}`"),
            _ => String::new(),
        };
        let _ = writeln!(
            out,
            "- {} `{}` {}",
            d.severity.as_str(),
            d.kind.as_str(),
            d.message
        );
        if !location.is_empty() {
            let _ = writeln!(out, "  {location}");
        }
    }
    if diagnostics.len() > 25 {
        let _ = writeln!(out, "- … {} more", diagnostics.len() - 25);
    }
    let _ = writeln!(out);
}
