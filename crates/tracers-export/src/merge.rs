//! Merge multiple exported graph documents into one.
//!
//! Each input document is namespaced by its repository name so identical
//! relative paths in different repos don't collide. Afterwards, edges that
//! were `unresolved` in a single-repo scan get a second chance: if the
//! unresolved name now matches exactly one internal symbol in the merged
//! graph, the edge is retargeted and marked resolved.

use std::collections::{BTreeMap, BTreeSet};

use tracers_core::edge::{EdgeKind, ResolutionOrigin, ResolutionStatus};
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

    // Incident edge kinds per unresolved target — pass A must not bind a
    // `calls` edge to a same-named struct (or a `uses_type` edge to a
    // function); kind filtering mirrors `type_aware_retargets`.
    let mut incident_kinds: BTreeMap<String, BTreeSet<EdgeKind>> = BTreeMap::new();
    for edge in graph.edges() {
        if edge.target.starts_with("unresolved:") {
            incident_kinds
                .entry(edge.target.clone())
                .or_default()
                .insert(edge.kind);
        }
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
        if found.len() == 1 && kind_compatible(graph, &found[0], incident_kinds.get(unresolved_id))
        {
            retarget.insert(unresolved_id.clone(), found[0].clone());
        }
    }

    // Pass B: type-aware re-resolution for calls (above) and for
    // type/reference edges themselves — `uses_type`, `inherits`,
    // `implements` targets get the same anchor treatment so cross-repo
    // type references bridge repos, not just calls.
    for (unresolved_id, target) in type_aware_retargets(graph, &unresolved_names, &retarget) {
        retarget.insert(unresolved_id, target);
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

/// For each still-unresolved edge target, use the *source* node's type
/// context to pick among same-named candidates. Anchors are the qualified
/// name of the source's enclosing type (walked up through parents) plus
/// every type reachable via `uses_type`/`inherits`/`implements` edges.
/// A candidate matches when its qualified name sits under an anchor
/// (`Anchor.name` / `Anchor::name`) or its owner short-name equals an
/// anchor's short name. Only unambiguous single candidates retarget.
fn type_aware_retargets(
    graph: &Graph,
    unresolved_names: &BTreeMap<String, String>,
    already: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    const ANCHOR_KINDS: &[EdgeKind] =
        &[EdgeKind::UsesType, EdgeKind::Inherits, EdgeKind::Implements];
    // unresolved id -> (source node ids, incident edge kinds). Kind
    // compatibility below keeps a `uses_type` edge from retargeting to a
    // same-named function and vice versa.
    let mut sources_of: BTreeMap<String, (Vec<String>, BTreeSet<EdgeKind>)> = BTreeMap::new();
    for edge in graph.edges() {
        if unresolved_names.contains_key(&edge.target) && !already.contains_key(&edge.target) {
            let entry = sources_of
                .entry(edge.target.clone())
                .or_insert_with(|| (Vec::new(), BTreeSet::new()));
            entry.0.push(edge.source.clone());
            entry.1.insert(edge.kind);
        }
    }
    if sources_of.is_empty() {
        return BTreeMap::new();
    }

    // Index internal symbols by short name for candidate lookup.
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
        by_name
            .entry(node.name.clone())
            .or_default()
            .push(node.id.clone());
    }

    let mut retarget = BTreeMap::new();
    for (unresolved_id, (sources, edge_kinds)) in &sources_of {
        let name = unresolved_names
            .get(unresolved_id)
            .cloned()
            .unwrap_or_default();
        let candidates = by_name.get(&name).cloned().unwrap_or_default();
        if candidates.is_empty() {
            continue;
        }
        // Restrict candidates to node kinds compatible with every incident
        // edge kind; kinds with no mapping (references, depends_on) accept
        // anything, so an unmapped edge kind disables filtering entirely.
        let allowed: Option<BTreeSet<NodeKind>> = edge_kinds
            .iter()
            .map(edge_target_kinds)
            .reduce(|acc, kinds| match (acc, kinds) {
                (Some(acc), Some(kinds)) => Some(acc.union(&kinds).cloned().collect()),
                _ => None,
            })
            .flatten();
        let candidates: Vec<String> = match &allowed {
            Some(kinds) => candidates
                .into_iter()
                .filter(|id| graph.node(id).is_some_and(|n| kinds.contains(&n.kind)))
                .collect(),
            None => candidates,
        };
        if candidates.is_empty() {
            continue;
        }
        // Exactly one kind-compatible candidate is unambiguous regardless
        // of repo — type references legitimately cross repository
        // boundaries.
        if candidates.len() == 1 {
            retarget.insert(unresolved_id.clone(), candidates[0].clone());
            continue;
        }
        // Calls-only heuristic for the same-repo fallback below.
        let calls_only = edge_kinds.iter().all(|k| *k == EdgeKind::Calls);
        // Gather anchor (slug, qualified, short) type names from every
        // caller. The slug — the `repo/` prefix `namespace_node` puts on
        // `file` — keeps same-named types in different repos distinct.
        let mut anchors: BTreeSet<(String, String, String)> = BTreeSet::new();
        for source_id in sources {
            let Some(source_node) = graph.node(source_id) else {
                continue;
            };
            let slug = source_node
                .file
                .as_deref()
                .and_then(|f| f.split_once('/').map(|(s, _)| s.to_string()))
                .unwrap_or_default();
            let mut current = Some(source_node);
            // Walk up to 3 parents: local fn -> method -> type.
            for _ in 0..3 {
                let Some(node) = current else { break };
                if let Some((oqn, oshort)) = type_owner(node) {
                    anchors.insert((slug.clone(), oqn, oshort));
                }
                current = node.parent.as_deref().and_then(|p| graph.node(p));
            }
            // Direct type edges from the source node itself.
            for edge in graph.edges() {
                if edge.source != *source_id || !ANCHOR_KINDS.contains(&edge.kind) {
                    continue;
                }
                if let Some(target) = graph.node(&edge.target) {
                    if let Some(qn) = target
                        .qualified_name
                        .as_deref()
                        .or(Some(target.name.as_str()))
                    {
                        let short = qn.rsplit(['.', ':']).next().unwrap_or(qn).to_string();
                        anchors.insert((slug.clone(), qn.to_string(), short));
                    }
                }
            }
        }
        if anchors.is_empty() {
            continue;
        }
        // Keep candidates whose qualified name lives under an anchor in the
        // same repo slug.
        let mut found: BTreeSet<String> = BTreeSet::new();
        for cand_id in &candidates {
            let Some(cand) = graph.node(cand_id) else {
                continue;
            };
            let Some(cqn) = cand.qualified_name.as_deref() else {
                continue;
            };
            let cand_slug = cand
                .file
                .as_deref()
                .and_then(|f| f.split_once('/').map(|(s, _)| s.to_string()))
                .unwrap_or_default();
            let owner = type_owner(cand);
            let matches_anchor = anchors.iter().any(|(slug, aqn, ashort)| {
                *slug == cand_slug
                    && (cqn.starts_with(&format!("{aqn}."))
                        || cqn.starts_with(&format!("{aqn}::"))
                        || owner
                            .as_ref()
                            .is_some_and(|(oqn, oshort)| oshort == ashort || oqn == aqn))
            });
            if matches_anchor {
                found.insert(cand_id.clone());
            }
        }
        if found.len() == 1 {
            retarget.insert(unresolved_id.clone(), found.into_iter().next().unwrap());
            continue;
        }
        // Same-repo fallback (calls only): when the name exists in several
        // repos and no type anchor matched, the caller's own repository is
        // the strongest remaining signal — internal calls almost always
        // stay in-repo. Exactly one same-slug candidate resolves.
        if !calls_only {
            continue;
        }
        let mut same_repo: BTreeSet<String> = BTreeSet::new();
        for source_id in sources {
            let Some(source_node) = graph.node(source_id) else {
                continue;
            };
            let slug = source_node
                .file
                .as_deref()
                .and_then(|f| f.split_once('/').map(|(s, _)| s.to_string()))
                .unwrap_or_default();
            for cand_id in &candidates {
                let Some(cand) = graph.node(cand_id) else {
                    continue;
                };
                let cand_slug = cand
                    .file
                    .as_deref()
                    .and_then(|f| f.split_once('/').map(|(s, _)| s.to_string()))
                    .unwrap_or_default();
                if cand_slug == slug {
                    same_repo.insert(cand_id.clone());
                }
            }
        }
        if same_repo.len() == 1 {
            retarget.insert(unresolved_id.clone(), same_repo.into_iter().next().unwrap());
        }
    }
    retarget
}

/// `(qualified owner, short owner name)` for a symbol's enclosing type —
/// the qualified name minus its last segment, e.g. `pkg.Mod.Cls` for
/// `pkg.Mod.Cls.method`. Returns `None` for unqualified or top-level names.
fn type_owner(node: &Node) -> Option<(String, String)> {
    let qn = node.qualified_name.as_deref()?;
    let idx = qn.rfind(['.', ':'])?;
    let owner_qn = &qn[..idx];
    if owner_qn.is_empty() {
        return None;
    }
    let short = owner_qn
        .rsplit(['.', ':'])
        .next()
        .unwrap_or(owner_qn)
        .to_string();
    Some((owner_qn.to_string(), short))
}

/// True when `node_id`'s kind is acceptable for every incident edge kind.
/// An empty/missing kind set or any unmapped edge kind accepts everything.
fn kind_compatible(graph: &Graph, node_id: &str, edge_kinds: Option<&BTreeSet<EdgeKind>>) -> bool {
    let Some(kinds) = edge_kinds else {
        return true;
    };
    let allowed: Option<BTreeSet<NodeKind>> = kinds
        .iter()
        .map(edge_target_kinds)
        .reduce(|acc, k| match (acc, k) {
            (Some(acc), Some(k)) => Some(acc.union(&k).cloned().collect()),
            _ => None,
        })
        .flatten();
    let Some(allowed) = allowed else {
        return true;
    };
    graph
        .node(node_id)
        .is_none_or(|n| allowed.contains(&n.kind))
}

/// Node kinds a retargeted edge of `kind` may legitimately point at.
/// `None` means "no constraint" — the edge kind carries no type signal
/// (references, imports of arbitrary modules, …) and any candidate kind
/// is acceptable.
fn edge_target_kinds(kind: &EdgeKind) -> Option<BTreeSet<NodeKind>> {
    use NodeKind::*;
    let set = |kinds: &[NodeKind]| Some(kinds.iter().copied().collect());
    match kind {
        EdgeKind::Calls => set(&[Function, Method, Constructor]),
        EdgeKind::UsesType | EdgeKind::Inherits | EdgeKind::Implements => set(&[
            Class, Struct, Interface, Trait, Enum, Type, Module, Namespace,
        ]),
        EdgeKind::Imports | EdgeKind::DependsOn => set(&[Module, Package, Namespace, File]),
        EdgeKind::Overrides | EdgeKind::Defines => set(&[Function, Method]),
        _ => None,
    }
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
