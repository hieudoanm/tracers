//! `serve` command: a read-only HTTP query API over a built graph.
//!
//! `tracers serve <path> [--graph file.json] [--addr 127.0.0.1:8080]`
//! loads the graph once, then answers GET requests as JSON. Endpoints:
//!
//! * `GET /health` — liveness
//! * `GET /stats` — graph statistics
//! * `GET /node?selector=X` — resolve a symbol/file selector to a node
//! * `GET /neighbors?kind=callers|callees|refs|dependents|reach&symbol=X&depth=N&limit=N`
//! * `GET /deps?target=X&transitive=1&depth=N&limit=N`
//! * `GET /impact?target=X&depth=N&limit=N`
//! * `GET /path?source=X&target=X&depth=N`
//! * `GET /communities`, `GET /hubs?limit=N`, `GET /findings?min=warning`
//! * `GET /graph` — the full exported graph document (when available)
//!
//! Transport is hand-rolled HTTP/1.1 (same approach as `mcp_http`) — no
//! async runtime needed for a read-only local API. `--token` requires
//! `Authorization: Bearer <token>` on every request.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use serde_json::{Value, json};
use tracers_core::edge::EdgeKind;
use tracers_core::graph::{FindingSeverity, communities, evaluate_findings, metrics};
use tracers_core::query::QueryOptions;
use tracers_core::{Graph, Query};
use tracers_export::GraphDocument;

use crate::cli::queries::resolve_target;
use crate::cli::report::load_graph_and_document as load_graph_and_document_for_serve;

const MAX_HEADER_BYTES: usize = 64 * 1024;

struct Server {
    graph: Graph,
    document: Option<GraphDocument>,
    repository_name: String,
}

fn neighbors_json(neighbors: &[tracers_core::Neighbor]) -> Value {
    Value::Array(
        neighbors
            .iter()
            .map(|n| {
                json!({
                    "node": n.node,
                    "edge": {
                        "kind": n.edge.kind.as_str(),
                        "status": n.edge.status.as_str(),
                        "origin": n.edge.origin.as_str(),
                    },
                    "depth": n.depth,
                })
            })
            .collect(),
    )
}

fn options_from(params: &BTreeMap<String, String>) -> QueryOptions {
    let depth = params
        .get("depth")
        .and_then(|v| v.parse().ok())
        .unwrap_or(32);
    let limit = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    QueryOptions::default().with_depth(depth).with_limit(limit)
}

fn handle(server: &Server, method: &str, target: &str) -> (u16, Value) {
    if method != "GET" && method != "HEAD" {
        return (405, json!({"error": "method not allowed"}));
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target, ""),
    };
    let params = parse_query(query);
    let graph = &server.graph;

    match path {
        "/health" => (
            200,
            json!({"status": "ok", "repository": server.repository_name}),
        ),
        "/stats" => {
            let stats = graph.stats(
                server
                    .document
                    .as_ref()
                    .map(|d| d.diagnostics.as_slice())
                    .unwrap_or(&[]),
            );
            (200, serde_json::to_value(stats).unwrap_or_default())
        }
        "/node" => {
            let Some(selector) = params.get("selector") else {
                return (400, json!({"error": "missing selector"}));
            };
            match resolve_target(graph, selector) {
                Ok(node) => (200, serde_json::to_value(node).unwrap_or_default()),
                Err(err) => (404, json!({"error": err.to_string()})),
            }
        }
        "/neighbors" => {
            let Some(kind) = params.get("kind").map(String::as_str) else {
                return (
                    400,
                    json!({"error": "missing kind (callers|callees|refs|dependents|reach)"}),
                );
            };
            let Some(symbol) = params.get("symbol") else {
                return (400, json!({"error": "missing symbol"}));
            };
            let node = match resolve_target(graph, symbol) {
                Ok(node) => node,
                Err(err) => return (404, json!({"error": err.to_string()})),
            };
            let query = Query::new(graph);
            let options = options_from(&params);
            let neighbors = match kind {
                "callers" => query.callers(&node.id, &options),
                "callees" => query.callees(&node.id, &options),
                "refs" => {
                    let options = options.with_edges(&[
                        EdgeKind::Calls,
                        EdgeKind::References,
                        EdgeKind::UsesType,
                    ]);
                    query.reverse_traverse(&node.id, &options, &[])
                }
                "dependents" => query.reverse_dependencies_refs(&node.id, &options),
                "reach" => query.reachable(&node.id, &options),
                _ => {
                    return (
                        400,
                        json!({"error": "unknown kind; expected callers|callees|refs|dependents|reach"}),
                    );
                }
            };
            (200, neighbors_json(&neighbors))
        }
        "/deps" => {
            let Some(target) = params.get("target") else {
                return (400, json!({"error": "missing target"}));
            };
            let node = match resolve_target(graph, target) {
                Ok(node) => node,
                Err(err) => return (404, json!({"error": err.to_string()})),
            };
            let query = Query::new(graph);
            let options = options_from(&params);
            let deps = if params
                .get("transitive")
                .is_some_and(|v| v == "1" || v == "true")
            {
                query.transitive_dependencies(&node.id, &options)
            } else {
                query.direct_dependencies(&node.id, &options)
            };
            (200, neighbors_json(&deps))
        }
        "/impact" => {
            let Some(target) = params.get("target") else {
                return (400, json!({"error": "missing target"}));
            };
            let node = match resolve_target(graph, target) {
                Ok(node) => node,
                Err(err) => return (404, json!({"error": err.to_string()})),
            };
            let query = Query::new(graph);
            let impacts = query.impact(&node.id, &options_from(&params));
            (
                200,
                Value::Array(
                    impacts
                        .iter()
                        .map(|i| {
                            json!({
                                "node": i.node,
                                "depth": i.depth,
                                "path": i.path.iter().map(|n| n.id.clone()).collect::<Vec<_>>(),
                                "via": i.via.iter().map(|k| k.as_str()).collect::<Vec<_>>(),
                            })
                        })
                        .collect(),
                ),
            )
        }
        "/path" => {
            let (Some(source), Some(target)) = (params.get("source"), params.get("target")) else {
                return (400, json!({"error": "missing source or target"}));
            };
            let (source_node, target_node) =
                match (resolve_target(graph, source), resolve_target(graph, target)) {
                    (Ok(s), Ok(t)) => (s, t),
                    (Err(e), _) | (_, Err(e)) => return (404, json!({"error": e.to_string()})),
                };
            let query = Query::new(graph);
            let result = query.path(&source_node.id, &target_node.id, &options_from(&params));
            (
                200,
                json!({
                    "found": result.found,
                    "nodes": result.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>(),
                    "edges": result.edges.iter().map(|e| json!({
                        "kind": e.kind.as_str(),
                        "status": e.status.as_str(),
                    })).collect::<Vec<_>>(),
                }),
            )
        }
        "/communities" => {
            let communities = communities::detect(graph);
            (
                200,
                Value::Array(
                    communities
                        .iter()
                        .map(|c| {
                            json!({
                                "id": c.id,
                                "label": c.label,
                                "size": c.size,
                                "members": c.members,
                            })
                        })
                        .collect(),
                ),
            )
        }
        "/hubs" => {
            let limit = params
                .get("limit")
                .and_then(|v| v.parse().ok())
                .unwrap_or(20);
            let hubs = metrics::top_hubs(graph);
            (
                200,
                Value::Array(
                    hubs.iter()
                        .take(limit)
                        .map(|h| {
                            json!({
                                "id": h.id,
                                "name": h.name,
                                "kind": h.kind.as_str(),
                                "file": h.file,
                                "inDegree": h.in_degree,
                                "outDegree": h.out_degree,
                                "degree": h.degree,
                            })
                        })
                        .collect(),
                ),
            )
        }
        "/findings" => {
            let min = params
                .get("min")
                .and_then(|v| FindingSeverity::parse(v))
                .unwrap_or(FindingSeverity::Info);
            let findings = evaluate_findings(graph);
            (
                200,
                Value::Array(
                    findings
                        .iter()
                        .filter(|f| f.severity >= min)
                        .map(|f| serde_json::to_value(f).unwrap_or_default())
                        .collect(),
                ),
            )
        }
        "/graph" => match &server.document {
            Some(document) => (200, serde_json::to_value(document).unwrap_or_default()),
            None => (
                404,
                json!({"error": "graph document not available for this input"}),
            ),
        },
        _ => (404, json!({"error": "not found"})),
    }
}

fn parse_query(query: &str) -> BTreeMap<String, String> {
    let mut params = BTreeMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        params.insert(percent_decode(key), percent_decode(value));
    }
    params
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = &text[i + 1..i + 3];
                if let Ok(value) = u8::from_str_radix(hex, 16) {
                    out.push(value);
                    i += 3;
                    continue;
                }
                out.push(bytes[i]);
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn respond(stream: &mut std::net::TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())
}

fn handle_connection(
    stream: &mut std::net::TcpStream,
    token: Option<&str>,
    server: &Arc<Server>,
) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let header_end = loop {
        let mut chunk = [0u8; 8192];
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > MAX_HEADER_BYTES {
            return respond(stream, 431, r#"{"error":"request headers too large"}"#);
        }
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };

    let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");

    let mut authorized = token.is_none();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("authorization") {
                if let Some(expected) = token {
                    authorized = value.trim() == format!("Bearer {expected}");
                }
            }
        }
    }
    if !authorized {
        return respond(stream, 401, r#"{"error":"unauthorized"}"#);
    }

    let endpoint = target.split('?').next().unwrap_or(target);
    crate::cli::querylog::record("serve", endpoint, json!({"params": target}));
    let (status, value) = handle(server, method, target);
    let body = serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_string());
    respond(stream, status, &body)
}

/// `tracers serve` — load the graph once and answer HTTP queries until the
/// process exits.
pub(crate) fn cmd_serve(
    path: &Path,
    graph_file: Option<&Path>,
    addr: &str,
    token: Option<String>,
) -> Result<()> {
    let (graph, document) = load_graph_and_document_for_serve(path, graph_file)
        .context("failed to load graph for serving")?;
    let repository_name = document.repository.name.clone();
    let server = Arc::new(Server {
        graph,
        document: Some(document),
        repository_name,
    });

    let listener = TcpListener::bind(addr).with_context(|| format!("failed to bind {addr}"))?;
    eprintln!("tracers serve listening on http://{addr} (Ctrl-C to stop)");
    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                let server = Arc::clone(&server);
                let token = token.clone();
                std::thread::spawn(move || {
                    let _ = handle_connection(&mut stream, token.as_deref(), &server);
                });
            }
            Err(err) => eprintln!("accept failed: {err}"),
        }
    }
    Ok(())
}
