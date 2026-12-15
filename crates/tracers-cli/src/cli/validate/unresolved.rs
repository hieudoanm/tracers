use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;

use crate::cli::scan::load_or_build_graph;

pub(crate) fn cmd_unresolved(path: &Path, graph_file: Option<&Path>) -> Result<()> {
    let loaded = load_or_build_graph(path, graph_file)?;
    let graph = &loaded.graph;

    // unresolved:* node id -> display name (everything after the lang prefix)
    let mut unresolved_names: BTreeMap<String, String> = BTreeMap::new();
    let mut unresolved_by_lang: BTreeMap<String, usize> = BTreeMap::new();
    for node in graph.nodes() {
        if let Some(rest) = node.id.strip_prefix("unresolved:") {
            let (lang, name) = rest
                .split_once(':')
                .map(|(l, n)| (l.to_string(), n.to_string()))
                .unwrap_or_else(|| ("unknown".to_string(), rest.to_string()));
            unresolved_names.insert(node.id.clone(), name);
            *unresolved_by_lang.entry(lang).or_default() += 1;
        }
    }

    let mut edges_by_kind: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut target_hits: BTreeMap<String, usize> = BTreeMap::new();
    let mut source_langs: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0usize;
    for edge in graph.edges() {
        if !unresolved_names.contains_key(&edge.target) {
            continue;
        }
        total += 1;
        *edges_by_kind.entry(edge.kind.as_str()).or_default() += 1;
        if let Some(name) = unresolved_names.get(&edge.target) {
            *target_hits.entry(name.clone()).or_default() += 1;
        }
        if let Some(source) = graph.node(&edge.source) {
            if let Some(lang) = source.language {
                *source_langs.entry(lang.as_str().to_string()).or_default() += 1;
            }
        }
    }

    println!("Unresolved edges: {total}");
    println!("Unresolved targets: {}\n", unresolved_names.len());

    if !edges_by_kind.is_empty() {
        println!("By edge kind:");
        for (kind, count) in &edges_by_kind {
            println!("  {kind}: {count}");
        }
        println!();
    }
    if !unresolved_by_lang.is_empty() {
        println!("Target language (from unresolved id prefix):");
        for (lang, count) in &unresolved_by_lang {
            println!("  {lang}: {count}");
        }
        println!();
    }
    if !source_langs.is_empty() {
        println!("Source language:");
        for (lang, count) in &source_langs {
            println!("  {lang}: {count}");
        }
        println!();
    }

    if !target_hits.is_empty() {
        println!("Top unresolved targets:");
        let mut hits: Vec<_> = target_hits.into_iter().collect();
        hits.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (name, count) in hits.iter().take(20) {
            // Hint: does an external_symbol node exist for this name? If so,
            // indexing that package would resolve these edges.
            let hint = graph
                .nodes()
                .iter()
                .find(|n| n.kind == tracers_core::node::NodeKind::ExternalSymbol && n.name == *name)
                .map(|_| "  <- external_symbol indexed")
                .unwrap_or("");
            println!("  {count:>5}  {name}{hint}");
        }
        if hits.len() > 20 {
            println!("  ... and {} more", hits.len() - 20);
        }
    }

    Ok(())
}
