//! Merge multiple exported graph documents into one.
//!
//! Each input document is namespaced by its repository name so identical
//! relative paths in different repos don't collide. Afterwards, edges that
//! were `unresolved` in a single-repo scan get a second chance: if the
//! unresolved name now matches exactly one internal symbol in the merged
//! graph, the edge is retargeted and marked resolved.

use std::collections::{BTreeMap, BTreeSet};

use tracers_core::edge::{ResolutionOrigin, ResolutionStatus};
use tracers_core::graph::Graph;
use tracers_core::node::{Node, NodeKind};

use crate::export::export_graph;
use crate::types::{GraphDocument, LanguageInfo};

/// Result of [`merge_documents`]: the merged document plus counters for the
/// CLI summary.
#[derive(Debug)]
pub struct MergeResult {
    pub document: GraphDocument,
    pub inputs: usize,
    pub nodes_added: usize,
    pub edges_added: usize,
    pub cross_resolved: usize,
}

/// Merge exported graph documents into a single document.
///
/// `slugs` optionally pins the namespace label per input (same length as
/// `documents`); when `None`, each document's repository name is used.
pub fn merge_documents(
    documents: &[GraphDocument],
    slugs: Option<&[String]>,
    languages: &[LanguageInfo],
    cache_enabled: bool,
) -> Result<MergeResult, tracers_core::CoreError> {
    let mut graph = Graph::new();
    let mut nodes_added = 0usize;
    let mut edges_added = 0usize;

    let repository_name = if documents.len() == 1 {
        documents[0].repository.name.clone()
    } else {
        format!(
            "merged: {}",
            documents
                .iter()
                .map(|d| d.repository.name.as_str())
                .collect::<Vec<_>>()
                .join(" + ")
        )
    };

    // Pass 1: namespace + insert nodes. Repository nodes are skipped — the
    // merged graph gets a single fresh one below.
    let mut id_map_per_doc: Vec<BTreeMap<String, String>> = Vec::new();
    for (index, document) in documents.iter().enumerate() {
        let slug = slugs
            .and_then(|s| s.get(index))
            .cloned()
            .unwrap_or_else(|| slugify(&document.repository.name, index));
        let mut map = BTreeMap::new();
        for node in &document.nodes {
            if node.kind == NodeKind::Repository {
                continue;
            }
            let (new_node, new_id) = namespace_node(node, &slug);
            map.insert(node.id.clone(), new_id.clone());
            if graph.add_node(new_node)? {
                nodes_added += 1;
            }
        }
        id_map_per_doc.push(map);
    }
    graph.add_node(tracers_core::graph::repository_node(&repository_name))?;

    // Pass 2: remap edge endpoints and insert.
    for (index, document) in documents.iter().enumerate() {
        let map = &id_map_per_doc[index];
        for edge in &document.edges {
            let mut edge = edge.clone();
            edge.source = map
                .get(&edge.source)
                .cloned()
                .unwrap_or_else(|| edge.source.clone());
            edge.target = map
                .get(&edge.target)
                .cloned()
                .unwrap_or_else(|| edge.target.clone());
            // Sites carry no node references; keep them.
            graph.add_edge(edge)?;
            edges_added += 1;
        }
    }
    graph.finalize();

    // Pass 3: cross-repo resolution of `unresolved:` targets.
    let cross_resolved = cross_resolve_unresolved(&mut graph);

    // Rebuild a document. Repository metadata describes the merge, not any
    // single input; communities are recomputed by export_graph.
    let diagnostics: Vec<_> = documents
        .iter()
        .flat_map(|d| d.diagnostics.clone())
        .collect();
    let document = export_graph(
        &graph,
        &repository_name,
        "(merged)",
        &diagnostics,
        Some(graph.stats(&diagnostics)),
        languages,
        &[],
        cache_enabled,
        "merged",
        &[],
    );

    Ok(MergeResult {
        document,
        inputs: documents.len(),
        nodes_added,
        edges_added,
        cross_resolved,
    })
}

/// Rewrite a node's ID and file path under `slug/` so two repos can share
/// relative paths without colliding. Non-file-scoped IDs (external,
/// unresolved, framework, repository) are shared identities and pass
/// through unchanged.
fn namespace_node(node: &Node, slug: &str) -> (Node, String) {
    let mut node = node.clone();
    let new_id = namespace_id(&node.id, slug);
    node.id = new_id.clone();
    if let Some(file) = &mut node.file {
        *file = format!("{slug}/{file}");
    }
    (node, new_id)
}

fn namespace_id(id: &str, slug: &str) -> String {
    // file:<path>
    if let Some(rest) = id.strip_prefix("file:") {
        return format!("file:{slug}/{rest}");
    }
    // package:<dir> / module:<path>
    for prefix in ["package:", "module:"] {
        if let Some(rest) = id.strip_prefix(prefix) {
            if rest.is_empty() {
                return format!("{prefix}{slug}");
            }
            return format!("{prefix}{slug}/{rest}");
        }
    }
    // <kind>:<path>::<qualified>[~ordinal] — symbol ids embed the file path
    // before the first "::".
    if let Some((head, tail)) = id.split_once("::") {
        if let Some((kind, path)) = head.split_once(':') {
            if !kind.is_empty()
                && NodeKind::parse_name(kind).is_some()
                && !matches!(kind, "repository" | "external" | "unresolved" | "framework")
            {
                return format!("{kind}:{slug}/{path}::{tail}");
            }
        }
    }
    id.to_string()
}

/// Second-chance resolution: for every edge still pointing at an
/// `unresolved:<lang>:<name>` node, look for exactly one internal node whose
/// qualified name or name matches. Unique matches retarget the edge and mark
/// it `resolved_internal` / `heuristic`.
fn cross_resolve_unresolved(graph: &mut Graph) -> usize {
    // Collect unresolved targets and their names.
    let unresolved_names: BTreeMap<String, String> = graph
        .nodes()
        .iter()
        .filter(|n| n.id.starts_with("unresolved:"))
        .map(|n| {
            let name = n.id.rsplit(':').next().unwrap_or("").to_string();
            (n.id.clone(), name)
        })
        .collect();
    if unresolved_names.is_empty() {
        return 0;
    }

    // Index candidate internal symbols by qualified name and short name.
    let mut by_qualified: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for node in graph.nodes() {
        if node.id.starts_with("unresolved:")
            || node.id.starts_with("external:")
            || matches!(
                node.kind,
                NodeKind::Repository | NodeKind::ExternalSymbol | NodeKind::Framework
            )
        {
            continue;
        }
        if let Some(q) = &node.qualified_name {
            by_qualified
                .entry(q.clone())
                .or_default()
                .push(node.id.clone());
        }
        by_name
            .entry(node.name.clone())
            .or_default()
            .push(node.id.clone());
    }

    // Decide retargets: unresolved id -> internal id (only unambiguous).
    let mut retarget: BTreeMap<String, String> = BTreeMap::new();
    for (unresolved_id, name) in &unresolved_names {
        let candidates = by_qualified
            .get(name)
            .or_else(|| by_name.get(name))
            .cloned()
            .unwrap_or_default();
        // Also try suffix match on qualified names (pkg.mod::name).
        let mut found = candidates;
        if found.is_empty() {
            for (q, ids) in &by_qualified {
                if q.rsplit("::").next() == Some(name.as_str())
                    || q.rsplit('.').next() == Some(name.as_str())
                {
                    found.extend(ids.iter().cloned());
                }
            }
            found.sort();
            found.dedup();
        }
        if found.len() == 1 {
            retarget.insert(unresolved_id.clone(), found[0].clone());
        }
    }
    if retarget.is_empty() {
        return 0;
    }

    // Rebuild the graph with retargeted edges. Unresolved nodes that end up
    // with no incident edges are dropped.
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    let mut edges = Vec::with_capacity(graph.edges().len());
    let mut resolved = 0usize;
    for edge in graph.edges() {
        let mut edge = edge.clone();
        let mut touched = false;
        if let Some(new_target) = retarget.get(&edge.target) {
            edge.target = new_target.clone();
            touched = true;
        }
        if let Some(new_source) = retarget.get(&edge.source) {
            edge.source = new_source.clone();
            touched = true;
        }
        if touched && edge.status == ResolutionStatus::Unresolved {
            edge.status = ResolutionStatus::ResolvedInternal;
            edge.origin = ResolutionOrigin::Heuristic;
            resolved += 1;
        }
        referenced.insert(edge.source.clone());
        referenced.insert(edge.target.clone());
        edges.push(edge);
    }

    let mut fresh = Graph::new();
    for node in graph.nodes() {
        let is_orphan_unresolved =
            node.id.starts_with("unresolved:") && !referenced.contains(&node.id);
        if !is_orphan_unresolved {
            let _ = fresh.add_node(node.clone());
        }
    }
    for edge in edges {
        let _ = fresh.add_edge(edge);
    }
    fresh.finalize();
    *graph = fresh;

    resolved
}

fn slugify(name: &str, index: usize) -> String {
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
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        format!("repo{index}")
    } else {
        slug
    }
}
