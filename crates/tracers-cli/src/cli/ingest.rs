//! `ingest` command: convert a SCIP index into a tracers graph document.

use std::path::Path;

use anyhow::{Context, Result};
use tracers_analysis::ingest::{graph_from_scip, parse_scip};
use tracers_export::{export_graph, to_json_string};

pub(crate) fn cmd_ingest(input: &Path, output: Option<&Path>) -> Result<()> {
    let bytes =
        std::fs::read(input).with_context(|| format!("failed to read {}", input.display()))?;
    let index = parse_scip(&bytes)
        .map_err(|e| anyhow::anyhow!("failed to parse SCIP index {}: {e}", input.display()))?;
    let repo_name = if index.project_root.is_empty() {
        input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "scip".to_string())
    } else {
        index.project_root.clone()
    };
    let mut languages: Vec<tracers_export::LanguageInfo> = Vec::new();
    for doc in &index.documents {
        if !doc.language.is_empty() && !languages.iter().any(|l| l.language == doc.language) {
            languages.push(tracers_export::LanguageInfo {
                language: doc.language.clone(),
                grammar: "scip".to_string(),
            });
        }
    }
    let graph = graph_from_scip(&index);
    let document = export_graph(
        &graph,
        &repo_name,
        &index.project_root,
        &[],
        None,
        &languages,
        &[],
        false,
        "scip",
        &languages
            .iter()
            .map(|l| l.language.clone())
            .collect::<Vec<_>>(),
    );
    let json = to_json_string(&document);
    match output {
        Some(path) => {
            std::fs::write(path, json)
                .with_context(|| format!("failed to write {}", path.display()))?;
            eprintln!(
                "Wrote {} nodes, {} edges to {}",
                document.nodes.len(),
                document.edges.len(),
                path.display()
            );
        }
        None => println!("{json}"),
    }
    Ok(())
}
