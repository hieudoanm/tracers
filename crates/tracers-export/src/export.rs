use tracers_core::{
    diagnostic::Diagnostic,
    edge::Edge,
    graph::{Graph, Stats},
    id,
    node::{Node, NodeKind},
};

use crate::types::{
    AnalysisMetadata, CommunityInfo, FrameworkInfo, GraphDocument, LanguageInfo, RepositoryMetadata,
};

/// Current schema version for the exported graph document.
pub const SCHEMA_VERSION: &str = "1.0";

/// Tracers crate version, injected at compile time.
pub const TRACERS_VERSION: &str = env!("CARGO_PKG_VERSION");

#[allow(clippy::too_many_arguments)]
pub fn export_graph(
    graph: &Graph,
    repository_name: &str,
    repository_root: &str,
    diagnostics: &[Diagnostic],
    statistics: Option<Stats>,
    languages: &[LanguageInfo],
    frameworks: &[FrameworkInfo],
    cache_enabled: bool,
    semantic_mode: &str,
    enabled_languages: &[String],
) -> GraphDocument {
    let _stats = statistics.as_ref();
    let mut nodes: Vec<Node> = graph.nodes().to_vec();
    let mut edges: Vec<Edge> = graph.edges().to_vec();

    // Deterministic ordering: nodes by ID, edges by (source, kind, target,
    // status, origin).
    nodes.sort_by(|a, b| a.id.cmp(&b.id));
    edges.sort_by(|a, b| {
        a.source
            .cmp(&b.source)
            .then(a.kind.cmp(&b.kind))
            .then(a.target.cmp(&b.target))
            .then(a.status.cmp(&b.status))
            .then(a.origin.cmp(&b.origin))
    });

    let communities = apply_community_metadata(&mut nodes, graph);

    let file_count = nodes.iter().filter(|n| n.kind == NodeKind::File).count();
    let language_count = languages.len();

    GraphDocument {
        schema_version: SCHEMA_VERSION.to_string(),
        tracers_version: TRACERS_VERSION.to_string(),
        repository: RepositoryMetadata {
            id: id::repository_id(),
            name: repository_name.to_string(),
            root: repository_root.to_string(),
            file_count,
            language_count,
        },
        analysis: AnalysisMetadata {
            format: "json".to_string(),
            cache_enabled,
            semantic_mode: semantic_mode.to_string(),
            languages: enabled_languages.to_vec(),
        },
        languages: languages.to_vec(),
        frameworks: frameworks.to_vec(),
        nodes: nodes.into_iter().collect(),
        edges: edges.into_iter().collect(),
        diagnostics: diagnostics.to_vec(),
        statistics,
        communities,
    }
}

/// Run community detection on `graph` and annotate `nodes` (which must be the
/// graph's nodes, in any order) with `metadata.community`. Any stale
/// `community` key is removed first so filtered or re-imported graphs never
/// carry membership from a different partition. Returns the community list
/// for the document's `communities` field.
pub fn apply_community_metadata(nodes: &mut [Node], graph: &Graph) -> Vec<CommunityInfo> {
    let communities = tracers_core::graph::communities::detect(graph);
    let mut community_of: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for community in &communities {
        for member in &community.members {
            community_of.insert(member.as_str(), community.id);
        }
    }
    for node in nodes.iter_mut() {
        node.metadata.remove("community");
        if let Some(community) = community_of.get(node.id.as_str()) {
            node.metadata
                .insert("community".to_string(), community.to_string());
        }
    }
    communities
        .iter()
        .map(|community| CommunityInfo {
            id: community.id,
            label: community.label.clone(),
            size: community.size,
        })
        .collect()
}
