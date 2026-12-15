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
) -> Result<()> {
    let (graph, document) = load_graph_and_document(path, graph_file)?;
    let content = tracers_export::to_markdown_report(
        &graph,
        &document.repository.name,
        &document.repository.root,
        &document.diagnostics,
        &document.languages,
        &document.frameworks,
    );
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
