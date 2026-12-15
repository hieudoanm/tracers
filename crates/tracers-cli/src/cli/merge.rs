//! `merge` command: combine exported graph JSON documents into one.
//!
//! Each input keeps its own repository namespace (`<repo>/path`) so identical
//! relative paths across repos do not collide. Unresolved edges get a
//! second-chance resolution pass against the merged symbol table.

use std::path::Path;

use anyhow::{Context, Result, bail};

/// `tracers merge <graph.json>... [-o out.json]`
pub(crate) fn cmd_merge(inputs: &[std::path::PathBuf], output: Option<&Path>) -> Result<()> {
    if inputs.len() < 2 {
        bail!("merge requires at least two graph JSON files");
    }
    let mut documents = Vec::with_capacity(inputs.len());
    for input in inputs {
        let document = tracers_export::load_document(input)
            .with_context(|| format!("failed to load {}", input.display()))?;
        documents.push(document);
    }

    let mut language_keys = std::collections::BTreeSet::new();
    let mut languages: Vec<tracers_export::LanguageInfo> = Vec::new();
    for document in &documents {
        for info in &document.languages {
            if language_keys.insert((info.language.clone(), info.grammar.clone())) {
                languages.push(info.clone());
            }
        }
    }

    let result = tracers_export::merge_documents(&documents, None, &languages, true)
        .context("failed to merge graphs")?;

    let content = tracers_export::to_json_string(&result.document);
    match output {
        Some(output_path) => {
            if let Some(parent) = output_path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            std::fs::write(output_path, &content)
                .with_context(|| format!("failed to write merged graph to {output_path:?}"))?;
        }
        None => print!("{content}"),
    }

    eprintln!(
        "Merged {} graph(s): {} nodes, {} edges, {} cross-repo resolutions",
        result.inputs, result.nodes_added, result.edges_added, result.cross_resolved
    );
    Ok(())
}
