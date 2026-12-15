//! `report` and `wiki` commands: composed human-readable exports.

use std::path::Path;

use anyhow::{Context, Result};
use tracers_core::Graph;
use tracers_export::GraphDocument;

use crate::cli::scan::{
    build_document, build_graph_for_path, cache_enabled, enabled_language_names,
    load_or_build_graph,
};

/// Resolve the graph plus the document metadata (repository name, languages,
/// frameworks, diagnostics) needed by composed exports.
pub(crate) fn load_graph_and_document(
    path: &Path,
    graph_file: Option<&Path>,
) -> Result<(Graph, GraphDocument)> {
    if let Some(file) = graph_file {
        let document = tracers_export::load_document(file)?;
        let graph = tracers_export::graph_from_document(&document)?;
        return Ok((graph, document));
    }
    let (result, config) = build_graph_for_path(path, &[], &[], None, false, None, None)?;
    let document = build_document(
        &result.graph,
        &result.diagnostics,
        &result.frameworks,
        &config,
        path,
        cache_enabled(&config, false),
        &enabled_language_names(&result.languages, &config),
    );
    Ok((result.graph, document))
}

/// `tracers report` — Markdown architecture report.
pub(crate) fn cmd_report(
    path: &Path,
    graph_file: Option<&Path>,
    output: Option<&Path>,
    format: &str,
) -> Result<()> {
    let (graph, document) = load_graph_and_document(path, graph_file)?;
    let content = match format {
        "markdown" => tracers_export::to_markdown_report(
            &graph,
            &document.repository.name,
            &document.repository.root,
            &document.diagnostics,
            &document.languages,
            &document.frameworks,
        ),
        "card" => share_card(&graph, &document),
        other => anyhow::bail!("unknown report format `{other}` (expected markdown or card)"),
    };
    match output {
        Some(output_path) => {
            if let Some(parent) = output_path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            std::fs::write(output_path, content)
                .with_context(|| format!("failed to write report to {output_path:?}"))?;
            eprintln!("Wrote report to {}", output_path.display());
        }
        None => print!("{content}"),
    }
    Ok(())
}

/// `tracers wiki` — per-node Markdown pages (Obsidian vault or docsify site).
pub(crate) fn cmd_wiki(
    path: &Path,
    graph_file: Option<&Path>,
    out_dir: &Path,
    docsify: bool,
) -> Result<()> {
    let loaded = load_or_build_graph(path, graph_file)?;
    let repository_name = if graph_file.is_some() {
        graph_file
            .and_then(|f| f.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("repository")
            .to_string()
    } else {
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("repository")
            .to_string()
    };
    let stats = tracers_export::write_wiki(&loaded.graph, &repository_name, out_dir, docsify)
        .with_context(|| format!("failed to write wiki to {}", out_dir.display()))?;
    eprintln!(
        "Wrote {} page(s) + index.md{} to {}",
        stats.pages,
        if docsify {
            " + index.html + _sidebar.md"
        } else {
            ""
        },
        out_dir.display()
    );
    Ok(())
}

// ── share card ───────────────────────────────────────────────────────────

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Self-contained HTML "share card": repository stats, top communities and
/// hotspots in a single screenshot-friendly page.
fn share_card(graph: &Graph, document: &GraphDocument) -> String {
    use tracers_core::graph::{communities, metrics};

    let stats = graph.stats(&document.diagnostics);
    let detected = communities::detect(graph);
    let mut communities_sorted = detected.clone();
    communities_sorted.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.id.cmp(&b.id)));
    let hotspots = metrics::symbol_hotspots(graph);
    let findings = tracers_core::graph::evaluate_findings_with_layers(graph, &[]);
    let mut sev_counts = std::collections::BTreeMap::new();
    for f in &findings {
        *sev_counts.entry(f.severity.as_str()).or_insert(0usize) += 1;
    }

    let mut h = String::new();
    h.push_str("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\">\n");
    h.push_str(&format!(
        "<title>{} — tracers card</title>\n<style>
body{{margin:0;background:#0d1117;color:#e6edf3;font-family:-apple-system,'Segoe UI',sans-serif}}
.card{{max-width:880px;margin:32px auto;padding:32px;background:#161b22;border:1px solid #30363d;border-radius:12px}}
h1{{margin:0 0 4px;font-size:26px}} .sub{{color:#8b949e;font-size:13px;margin-bottom:24px}}
.tiles{{display:grid;grid-template-columns:repeat(4,1fr);gap:12px;margin-bottom:24px}}
.tile{{background:#0d1117;border:1px solid #30363d;border-radius:8px;padding:14px}}
.tile b{{display:block;font-size:22px}} .tile span{{font-size:11px;color:#8b949e;text-transform:uppercase;letter-spacing:.05em}}
h2{{font-size:14px;color:#8b949e;text-transform:uppercase;letter-spacing:.05em;margin:20px 0 10px}}
table{{width:100%;border-collapse:collapse;font-size:13px}}
td,th{{padding:6px 8px;border-bottom:1px solid #21262d;text-align:left}}
th{{color:#8b949e;font-weight:600;font-size:11px;text-transform:uppercase}}
.bar{{height:8px;background:#30363d;border-radius:4px;overflow:hidden;margin-top:4px}}
.bar i{{display:block;height:100%;background:#58a6ff}}
.pill{{display:inline-block;padding:2px 8px;border-radius:10px;font-size:11px;background:#21262d}}
footer{{margin-top:24px;color:#6e7681;font-size:11px}}
</style></head><body><div class=\"card\">\n",
        esc(&document.repository.name)
    ));
    h.push_str(&format!(
        "<h1>{}</h1><div class=\"sub\">{} · {} languages · generated by tracers {}</div>\n",
        esc(&document.repository.name),
        esc(&document.repository.root),
        document.languages.len(),
        esc(&document.tracers_version)
    ));
    h.push_str("<div class=\"tiles\">\n");
    for (label, value) in [
        ("files", stats.files.to_string()),
        ("symbols", stats.symbols.to_string()),
        ("edges", stats.edges.to_string()),
        ("communities", detected.len().to_string()),
    ] {
        h.push_str(&format!(
            "<div class=\"tile\"><b>{}</b><span>{}</span></div>\n",
            esc(&value),
            label
        ));
    }
    h.push_str("</div>\n");

    h.push_str("<h2>Top communities</h2>\n<table>\n");
    let max_size = communities_sorted
        .first()
        .map(|c| c.size)
        .unwrap_or(1)
        .max(1);
    for c in communities_sorted.iter().take(8) {
        h.push_str(&format!(
            "<tr><td>{}</td><td style=\"width:40%\"><div class=\"bar\"><i style=\"width:{}%\"></i></div></td><td>{}</td></tr>\n",
            esc(&c.label),
            (c.size * 100 / max_size),
            c.size
        ));
    }
    h.push_str("</table>\n");

    h.push_str("<h2>Hotspots</h2>\n<table>\n<tr><th>symbol</th><th>kind</th><th>fan-in</th><th>fan-out</th><th>cx</th></tr>\n");
    for hot in hotspots.iter().take(8) {
        h.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            esc(&hot.name),
            hot.kind.as_str(),
            hot.fan_in,
            hot.fan_out,
            hot.complexity
                .map(|c| c.to_string())
                .unwrap_or_else(|| "—".into())
        ));
    }
    h.push_str("</table>\n");

    if !sev_counts.is_empty() {
        h.push_str("<h2>Findings</h2>\n<p>\n");
        for (sev, count) in &sev_counts {
            h.push_str(&format!("<span class=\"pill\">{sev}: {count}</span> "));
        }
        h.push_str("</p>\n");
    }
    h.push_str(&format!(
        "<footer>tracers {} · {} nodes · {} edges · deterministic local analysis</footer>\n</div></body></html>\n",
        esc(&document.tracers_version),
        stats.nodes,
        stats.edges
    ));
    h
}
