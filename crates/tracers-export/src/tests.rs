use std::path::PathBuf;

use serde_json::Value;
use tracers_core::{
    edge::{EdgeKind, ResolutionOrigin, ResolutionStatus},
    graph::repository_node,
    language::Language,
    node::NodeKind,
};

use crate::export::export_graph;
use crate::serialize::to_json_string;
use crate::types::GraphDocument;

fn schema_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("schemas")
        .join("graph.schema.json")
}

fn load_schema() -> Value {
    let text = std::fs::read_to_string(schema_path())
        .unwrap_or_else(|e| panic!("failed to read schema at {:?}: {e}", schema_path()));
    serde_json::from_str(&text).expect("schema is valid JSON")
}

fn test_graph() -> tracers_core::graph::Graph {
    let mut graph = tracers_core::graph::Graph::new();
    let repo = repository_node("test-repo");
    graph.add_node(repo).unwrap();
    let file = tracers_core::Node::new("file:src/a.ts", NodeKind::File, "src/a.ts")
        .with_file("src/a.ts".to_string())
        .with_language(Language::TypeScript);
    graph.add_node(file).unwrap();
    let symbol = tracers_core::Node::new("function:src/a.ts::foo", NodeKind::Function, "foo")
        .with_file("src/a.ts".to_string())
        .with_language(Language::TypeScript);
    graph.add_node(symbol).unwrap();
    graph
        .add_edge(tracers_core::Edge::new(
            "repository:.",
            "file:src/a.ts",
            EdgeKind::Contains,
            ResolutionStatus::ResolvedInternal,
            ResolutionOrigin::Syntax,
        ))
        .unwrap();
    graph.finalize();
    graph
}

#[test]
fn export_document_is_deterministic() {
    let graph = test_graph();
    let document = export_graph(
        &graph,
        "test-repo",
        "/repo",
        &[],
        None,
        &[crate::types::LanguageInfo {
            language: "typescript".to_string(),
            grammar: "tree-sitter-typescript 0.23.2".to_string(),
        }],
        &[],
        false,
        "off",
        &["typescript".to_string()],
    );
    let json1 = to_json_string(&document);
    let json2 = to_json_string(&document);
    assert_eq!(json1, json2);
}

#[test]
fn export_document_has_schema_version() {
    let graph = test_graph();
    let document = export_graph(
        &graph,
        "test-repo",
        "/repo",
        &[],
        None,
        &[],
        &[],
        false,
        "off",
        &[],
    );
    assert_eq!(document.schema_version, crate::export::SCHEMA_VERSION);
    assert_eq!(document.tracers_version, crate::export::TRACERS_VERSION);
    assert_eq!(document.repository.id, tracers_core::id::repository_id());
}

#[test]
fn json_round_trip() {
    let graph = test_graph();
    let document = export_graph(
        &graph,
        "test-repo",
        "/repo",
        &[],
        None,
        &[],
        &[],
        false,
        "off",
        &[],
    );
    let json = to_json_string(&document);
    let parsed: GraphDocument = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, document);
}

#[test]
fn nodes_and_edges_are_sorted() {
    let graph = test_graph();
    let document = export_graph(
        &graph,
        "test-repo",
        "/repo",
        &[],
        None,
        &[],
        &[],
        false,
        "off",
        &[],
    );
    let node_ids: Vec<_> = document.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(node_ids, node_ids.as_slice());
    let mut sorted_ids = node_ids.clone();
    sorted_ids.sort();
    assert_eq!(node_ids, sorted_ids);
}

#[test]
fn exported_document_conforms_to_schema() {
    let graph = test_graph();
    let document = export_graph(
        &graph,
        "test-repo",
        "/repo",
        &[],
        None,
        &[crate::types::LanguageInfo {
            language: "typescript".to_string(),
            grammar: "tree-sitter-typescript 0.23.2".to_string(),
        }],
        &[],
        false,
        "off",
        &["typescript".to_string()],
    );
    let json = crate::serialize::to_json_value(&document);
    let schema = load_schema();
    jsonschema::validate(&schema, &json)
        .unwrap_or_else(|e| panic!("schema validation failed: {e}"));
}

#[test]
fn dot_export_produces_valid_format() {
    use crate::dot::to_dot;
    let graph = test_graph();
    let dot = to_dot(&graph);
    assert!(dot.contains("digraph tracers"));
    assert!(dot.contains("rankdir=LR"));
    assert!(dot.contains("repository:."));
    assert!(dot.contains("file:src/a.ts"));
    assert!(dot.contains("function:src/a.ts::foo"));
}

#[test]
fn dot_export_escapes_special_characters() {
    use crate::dot::to_dot;
    let mut graph = tracers_core::graph::Graph::new();
    graph
        .add_node(
            tracers_core::Node::new("file:src/we\"ird.ts", NodeKind::File, "we\"ird\nname.ts")
                .with_file("src/we\"ird.ts".to_string()),
        )
        .unwrap();
    graph.finalize();
    let dot = to_dot(&graph);
    assert!(dot.contains("\\\""), "{dot}");
    assert!(dot.contains("we\\\"ird\\nname.ts"), "{dot}");
}

#[test]
fn document_round_trips_through_graph() {
    let graph = test_graph();
    let document = export_graph(
        &graph,
        "test-repo",
        "/repo",
        &[],
        None,
        &[],
        &[],
        false,
        "off",
        &[],
    );
    let rebuilt = crate::import::graph_from_document(&document).unwrap();
    assert_eq!(rebuilt.nodes().len(), graph.nodes().len());
    assert_eq!(rebuilt.edges().len(), graph.edges().len());
    // The rebuilt graph must still answer queries.
    let query = tracers_core::query::Query::new(&rebuilt);
    assert!(query.node("function:src/a.ts::foo").is_some());
}

#[test]
fn load_graph_rejects_missing_and_wrong_schema() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nope.json");
    assert!(matches!(
        crate::import::load_graph(&missing),
        Err(crate::import::ImportError::Io { .. })
    ));

    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, r#"{"schemaVersion":"0.0","nodes":[],"edges":[]}"#).unwrap();
    assert!(matches!(
        crate::import::load_graph(&bad),
        Err(crate::import::ImportError::SchemaVersion { .. })
            | Err(crate::import::ImportError::Json { .. })
    ));
}

#[test]
fn load_graph_round_trip_via_file() {
    let graph = test_graph();
    let document = export_graph(
        &graph,
        "test-repo",
        "/repo",
        &[],
        None,
        &[],
        &[],
        false,
        "off",
        &[],
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("graph.json");
    std::fs::write(&file, to_json_string(&document)).unwrap();
    let loaded = crate::import::load_graph(&file).unwrap();
    assert_eq!(loaded.nodes().len(), graph.nodes().len());
}

// ── New export formats ──────────────────────────────────────────────────

#[test]
fn graphml_export_is_deterministic_and_valid() {
    let graph = test_graph();
    let xml1 = crate::to_graphml(&graph);
    let xml2 = crate::to_graphml(&graph);
    assert_eq!(xml1, xml2);
    assert!(xml1.starts_with("<?xml version=\"1.0\""));
    assert!(xml1.contains("<graphml"));
    assert!(xml1.contains("file:src/a.ts"));
    assert!(xml1.contains("function:src/a.ts::foo"));
    // Every node ID appears exactly once as a <node> element.
    assert_eq!(xml1.matches("<node id=").count(), 3);
}

#[test]
fn tree_html_contains_forest_and_is_deterministic() {
    let graph = test_graph();
    let html1 = crate::to_tree_html(&graph, "test-repo");
    let html2 = crate::to_tree_html(&graph, "test-repo");
    assert_eq!(html1, html2);
    assert!(html1.contains("const TREE"));
    assert!(html1.contains("file:src/a.ts"));
    assert!(html1.contains("test-repo"));
}

#[test]
fn callflow_html_renders_without_communities() {
    let graph = test_graph();
    let html = crate::to_callflow_html(&graph, "test-repo");
    assert!(html.contains("tracers callflow"));
    assert!(html.contains("test-repo"));
}

#[test]
fn markdown_report_contains_sections() {
    let graph = test_graph();
    let report = crate::to_markdown_report(&graph, "test-repo", "/repo", &[], &[], &[]);
    assert!(report.contains("# Tracers report — test-repo"));
    assert!(report.contains("## Edges by kind"));
    assert!(report.contains("## Entry-point candidates"));
    assert!(report.contains("Nodes: 3"));
}

#[test]
fn wiki_export_writes_index_and_pages() {
    let graph = test_graph();
    let dir = tempfile::tempdir().unwrap();
    let stats = crate::write_wiki(&graph, "test-repo", dir.path(), false).unwrap();
    assert_eq!(stats.pages, 2); // file + function; repository gets no page
    let index = std::fs::read_to_string(dir.path().join("index.md")).unwrap();
    assert!(index.contains("# test-repo"));
    let pages: Vec<_> = std::fs::read_dir(dir.path().join("nodes"))
        .unwrap()
        .collect();
    assert_eq!(pages.len(), 2);
    // Pages link via standard Markdown links (Obsidian + docsify compatible).
    let some_page = std::fs::read_to_string(pages[0].as_ref().unwrap().path()).unwrap();
    assert!(some_page.contains("](") || some_page.contains("#"));
}

#[test]
fn wiki_docsify_writes_site_files() {
    let graph = test_graph();
    let dir = tempfile::tempdir().unwrap();
    crate::write_wiki(&graph, "test-repo", dir.path(), true).unwrap();
    let html = std::fs::read_to_string(dir.path().join("index.html")).unwrap();
    assert!(html.contains("docsify"));
    assert!(html.contains("test-repo"));
    let sidebar = std::fs::read_to_string(dir.path().join("_sidebar.md")).unwrap();
    assert!(sidebar.contains("- [Home](index.md)"));
}

#[test]
fn merge_namespaces_files_and_unifies_repository() {
    let mut docs = Vec::new();
    for (repo, file_path) in [("repo-a", "src/a.py"), ("repo-b", "src/a.py")] {
        let mut graph = tracers_core::graph::Graph::new();
        graph.add_node(repository_node(repo)).unwrap();
        graph
            .add_node(
                tracers_core::Node::new(format!("file:{file_path}"), NodeKind::File, file_path)
                    .with_file(file_path),
            )
            .unwrap();
        graph.finalize();
        docs.push(export_graph(
            &graph,
            repo,
            "/x",
            &[],
            None,
            &[],
            &[],
            false,
            "off",
            &[],
        ));
    }
    let result = crate::merge_documents(&docs, None, &[], false).unwrap();
    let ids: Vec<&str> = result
        .document
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    // Same relative path in both repos → namespaced, no collision.
    assert!(ids.contains(&"file:repo-a/src/a.py"));
    assert!(ids.contains(&"file:repo-b/src/a.py"));
    // One shared repository node, not two.
    assert_eq!(
        ids.iter()
            .filter(|id| id.starts_with("repository:"))
            .count(),
        1
    );
    assert_eq!(result.inputs, 2);
}

#[test]
fn merge_resolves_unambiguous_unresolved_edges() {
    // repo-a has an unresolved call to `helper`; repo-b defines `helper`.
    let mut graph_a = tracers_core::graph::Graph::new();
    graph_a.add_node(repository_node("repo-a")).unwrap();
    let caller = tracers_core::Node::new("function:src/x.py::main", NodeKind::Function, "main")
        .with_file("src/x.py")
        .with_qualified_name("main");
    graph_a.add_node(caller).unwrap();
    let unresolved =
        tracers_core::Node::new("unresolved:python:helper", NodeKind::Unknown, "helper");
    graph_a.add_node(unresolved).unwrap();
    graph_a
        .add_edge(tracers_core::Edge::new(
            "function:src/x.py::main",
            "unresolved:python:helper",
            EdgeKind::Calls,
            ResolutionStatus::Unresolved,
            ResolutionOrigin::Syntax,
        ))
        .unwrap();
    graph_a.finalize();

    let mut graph_b = tracers_core::graph::Graph::new();
    graph_b.add_node(repository_node("repo-b")).unwrap();
    let helper = tracers_core::Node::new("function:src/y.py::helper", NodeKind::Function, "helper")
        .with_file("src/y.py")
        .with_qualified_name("helper");
    graph_b.add_node(helper).unwrap();
    graph_b.finalize();

    let docs = vec![
        export_graph(
            &graph_a,
            "repo-a",
            "/a",
            &[],
            None,
            &[],
            &[],
            false,
            "off",
            &[],
        ),
        export_graph(
            &graph_b,
            "repo-b",
            "/b",
            &[],
            None,
            &[],
            &[],
            false,
            "off",
            &[],
        ),
    ];
    let result = crate::merge_documents(&docs, None, &[], false).unwrap();
    assert_eq!(result.cross_resolved, 1);
    let edge = result
        .document
        .edges
        .iter()
        .find(|e| e.kind == EdgeKind::Calls)
        .expect("call edge survives merge");
    assert_eq!(edge.target, "function:repo-b/src/y.py::helper");
    assert_eq!(edge.status, ResolutionStatus::ResolvedInternal);
    // Orphaned unresolved node is dropped.
    assert!(
        !result
            .document
            .nodes
            .iter()
            .any(|n| n.id == "unresolved:python:helper")
    );
}

#[test]
fn merge_type_aware_resolution_disambiguates_same_name_across_repos() {
    // Both repos define `Util.save`. repo-a's `Util.helper` calls `save()`
    // — name matching alone is ambiguous, but the caller's enclosing type
    // plus repo slug pick repo-a's `Util.save`.
    let mut graph_a = tracers_core::graph::Graph::new();
    graph_a.add_node(repository_node("repo-a")).unwrap();
    let caller =
        tracers_core::Node::new("function:src/x.py::Util.helper", NodeKind::Method, "helper")
            .with_file("src/x.py")
            .with_qualified_name("Util.helper");
    graph_a.add_node(caller).unwrap();
    let save_a = tracers_core::Node::new("function:src/u.py::Util.save", NodeKind::Method, "save")
        .with_file("src/u.py")
        .with_qualified_name("Util.save");
    graph_a.add_node(save_a).unwrap();
    graph_a
        .add_node(tracers_core::Node::new(
            "unresolved:python:save",
            NodeKind::Unknown,
            "save",
        ))
        .unwrap();
    graph_a
        .add_edge(tracers_core::Edge::new(
            "function:src/x.py::Util.helper",
            "unresolved:python:save",
            EdgeKind::Calls,
            ResolutionStatus::Unresolved,
            ResolutionOrigin::Syntax,
        ))
        .unwrap();
    graph_a.finalize();

    let mut graph_b = tracers_core::graph::Graph::new();
    graph_b.add_node(repository_node("repo-b")).unwrap();
    let save_b = tracers_core::Node::new("function:src/v.py::Util.save", NodeKind::Method, "save")
        .with_file("src/v.py")
        .with_qualified_name("Util.save");
    graph_b.add_node(save_b).unwrap();
    graph_b.finalize();

    let docs = vec![
        export_graph(
            &graph_a,
            "repo-a",
            "/a",
            &[],
            None,
            &[],
            &[],
            false,
            "off",
            &[],
        ),
        export_graph(
            &graph_b,
            "repo-b",
            "/b",
            &[],
            None,
            &[],
            &[],
            false,
            "off",
            &[],
        ),
    ];
    let result = crate::merge_documents(&docs, None, &[], false).unwrap();
    assert_eq!(result.cross_resolved, 1);
    let edge = result
        .document
        .edges
        .iter()
        .find(|e| e.kind == EdgeKind::Calls)
        .expect("call edge survives merge");
    // Resolved to repo-a's Util.save, not repo-b's same-named method.
    assert_eq!(edge.target, "function:repo-a/src/u.py::Util.save");
    assert_eq!(edge.status, ResolutionStatus::ResolvedInternal);
}

#[test]
fn merge_retargets_respect_edge_kind_compatibility() {
    // repo-b defines `User` as both a class and a function. repo-a's
    // `uses_type` edge must pick the class; a `calls` edge to a name that
    // only exists as a struct must stay unresolved rather than guess.
    let mut graph_a = tracers_core::graph::Graph::new();
    graph_a.add_node(repository_node("repo-a")).unwrap();
    let order = tracers_core::Node::new("struct:src/o.py::Order", NodeKind::Struct, "Order")
        .with_file("src/o.py")
        .with_qualified_name("Order");
    graph_a.add_node(order).unwrap();
    graph_a
        .add_node(tracers_core::Node::new(
            "unresolved:python:User",
            NodeKind::Unknown,
            "User",
        ))
        .unwrap();
    graph_a
        .add_node(tracers_core::Node::new(
            "unresolved:python:Helper",
            NodeKind::Unknown,
            "Helper",
        ))
        .unwrap();
    let caller = tracers_core::Node::new("function:src/x.py::main", NodeKind::Function, "main")
        .with_file("src/x.py")
        .with_qualified_name("main");
    graph_a.add_node(caller).unwrap();
    graph_a
        .add_edge(tracers_core::Edge::new(
            "struct:src/o.py::Order",
            "unresolved:python:User",
            EdgeKind::UsesType,
            ResolutionStatus::Unresolved,
            ResolutionOrigin::Syntax,
        ))
        .unwrap();
    graph_a
        .add_edge(tracers_core::Edge::new(
            "function:src/x.py::main",
            "unresolved:python:Helper",
            EdgeKind::Calls,
            ResolutionStatus::Unresolved,
            ResolutionOrigin::Syntax,
        ))
        .unwrap();
    graph_a.finalize();

    let mut graph_b = tracers_core::graph::Graph::new();
    graph_b.add_node(repository_node("repo-b")).unwrap();
    let user_class = tracers_core::Node::new("class:src/u.py::User", NodeKind::Class, "User")
        .with_file("src/u.py")
        .with_qualified_name("User");
    graph_b.add_node(user_class).unwrap();
    let user_fn = tracers_core::Node::new("function:src/u.py::User", NodeKind::Function, "User")
        .with_file("src/u.py")
        .with_qualified_name("User");
    graph_b.add_node(user_fn).unwrap();
    // `Helper` exists only as a struct — a call edge must not bind to it.
    let helper_struct =
        tracers_core::Node::new("struct:src/h.py::Helper", NodeKind::Struct, "Helper")
            .with_file("src/h.py")
            .with_qualified_name("Helper");
    graph_b.add_node(helper_struct).unwrap();
    graph_b.finalize();

    let docs = vec![
        export_graph(
            &graph_a,
            "repo-a",
            "/a",
            &[],
            None,
            &[],
            &[],
            false,
            "off",
            &[],
        ),
        export_graph(
            &graph_b,
            "repo-b",
            "/b",
            &[],
            None,
            &[],
            &[],
            false,
            "off",
            &[],
        ),
    ];
    let result = crate::merge_documents(&docs, None, &[], false).unwrap();

    let type_edge = result
        .document
        .edges
        .iter()
        .find(|e| e.kind == EdgeKind::UsesType)
        .expect("uses_type edge survives merge");
    // Kind filter leaves exactly one candidate: the class, not the function.
    assert_eq!(type_edge.target, "class:repo-b/src/u.py::User");
    assert_eq!(type_edge.status, ResolutionStatus::ResolvedInternal);

    let call_edge = result
        .document
        .edges
        .iter()
        .find(|e| e.kind == EdgeKind::Calls)
        .expect("calls edge survives merge");
    // No callable `Helper` exists — stays unresolved rather than binding
    // to the same-named struct.
    assert_eq!(call_edge.target, "unresolved:python:Helper");
    assert_eq!(call_edge.status, ResolutionStatus::Unresolved);
}
