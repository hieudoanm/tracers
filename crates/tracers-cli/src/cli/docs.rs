//! `docs` command: ingest Markdown/text documents into a tracers graph.

use std::path::Path;

use anyhow::{Context, Result};
use tracers_analysis::docs::graph_from_docs;
use tracers_export::{export_graph, to_json_string};

pub(crate) fn cmd_docs(dir: &Path, symbols: Option<&Path>, output: Option<&Path>) -> Result<()> {
    let symbol_graph = match symbols {
        Some(path) => {
            let document = tracers_export::load_document(path)
                .with_context(|| format!("failed to load symbol graph {}", path.display()))?;
            Some(tracers_export::graph_from_document(&document)?)
        }
        None => None,
    };

    let result = graph_from_docs(dir, symbol_graph.as_ref())
        .map_err(|e| anyhow::anyhow!("document ingest failed: {e}"))?;
    let repo_name = dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "docs".to_string());
    let languages = vec![tracers_export::LanguageInfo {
        language: "markdown".to_string(),
        grammar: "docs".to_string(),
    }];
    let document = export_graph(
        &result.graph,
        &repo_name,
        &dir.to_string_lossy(),
        &[],
        None,
        &languages,
        &[],
        false,
        "docs",
        &["markdown".to_string()],
    );
    let json = to_json_string(&document);
    match output {
        Some(path) => {
            std::fs::write(path, json)
                .with_context(|| format!("failed to write {}", path.display()))?;
            eprintln!(
                "Wrote {} documents ({} links, {} mentions, {} sql tables, {} sql enums) to {}",
                result.documents,
                result.links,
                result.mentions,
                result.sql_tables,
                result.sql_enums,
                path.display()
            );
        }
        None => println!("{json}"),
    }
    Ok(())
}
