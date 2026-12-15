//! MCP server over stdio JSON-RPC.
//!
//! Tools delegate to the `tracers` binary's own subcommands so MCP behaviour
//! always matches the CLI. Configure an MCP client with:
//! `tracers mcp`

use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::process::Command;

const SERVER_INFO: &str = "tracers-mcp";
const PROTOCOL_VERSION: &str = "2025-11-25";

fn arg(params: &Value, key: &str) -> Option<String> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
}

fn flag(args: &mut Vec<String>, params: &Value, key: &str, name: &str) {
    if arg(params, key).is_some() {
        args.push(format!("--{name}"));
        args.push(arg(params, key).unwrap());
    }
}

fn positional_path(args: &mut Vec<String>, params: &Value) {
    if let Some(path) = arg(params, "path") {
        args.push(path);
    }
}

fn symbol_query(command: &str, params: &Value) -> Vec<String> {
    let mut args = vec![command.to_string()];
    if let Some(symbol) = arg(params, "symbol") {
        args.push(symbol);
    }
    positional_path(&mut args, params);
    flag(&mut args, params, "max_depth", "max-depth");
    flag(&mut args, params, "max_results", "max-results");
    flag(&mut args, params, "graph", "graph");
    args
}

fn target_query(command: &str, params: &Value) -> Vec<String> {
    let mut args = vec![command.to_string()];
    if let Some(target) = arg(params, "target") {
        args.push(target);
    }
    positional_path(&mut args, params);
    if command == "deps" && params.get("transitive").and_then(Value::as_bool) == Some(true) {
        args.push("--transitive".to_string());
    }
    flag(&mut args, params, "max_depth", "max-depth");
    flag(&mut args, params, "max_results", "max-results");
    flag(&mut args, params, "graph", "graph");
    args
}

fn insight_args(command: &str, params: &Value) -> Vec<String> {
    let mut args = vec![command.to_string()];
    positional_path(&mut args, params);
    flag(&mut args, params, "limit", "limit");
    flag(&mut args, params, "min_size", "min-size");
    flag(&mut args, params, "graph", "graph");
    args
}

fn build_args(name: &str, params: &Value) -> Option<Vec<String>> {
    match name {
        "stats" | "cycles" | "validate" | "frameworks" => {
            let mut args = vec![name.to_string()];
            positional_path(&mut args, params);
            flag(&mut args, params, "graph", "graph");
            Some(args)
        }
        "communities" | "hubs" | "hotspots" => Some(insight_args(name, params)),
        "report" => {
            let mut args = vec!["report".to_string()];
            positional_path(&mut args, params);
            flag(&mut args, params, "graph", "graph");
            Some(args)
        }
        "explain" => {
            let mut args = vec!["explain".to_string()];
            if let Some(symbol) = arg(params, "symbol") {
                args.push(symbol);
            }
            positional_path(&mut args, params);
            flag(&mut args, params, "graph", "graph");
            Some(args)
        }
        "diagnose" => {
            let mut args = vec!["diagnose".to_string()];
            positional_path(&mut args, params);
            flag(&mut args, params, "min_severity", "min-severity");
            flag(&mut args, params, "format", "format");
            flag(&mut args, params, "limit", "limit");
            flag(&mut args, params, "layers", "layers");
            flag(&mut args, params, "graph", "graph");
            Some(args)
        }
        "affected" => {
            let mut args = vec!["affected".to_string()];
            positional_path(&mut args, params);
            flag(&mut args, params, "base", "base");
            flag(&mut args, params, "max_depth", "max-depth");
            flag(&mut args, params, "max_results", "max-results");
            flag(&mut args, params, "graph", "graph");
            Some(args)
        }
        "languages" => Some(vec!["languages".to_string()]),
        "roots" => {
            let mut args = vec!["roots".to_string()];
            positional_path(&mut args, params);
            flag(&mut args, params, "max_results", "max-results");
            flag(&mut args, params, "graph", "graph");
            Some(args)
        }
        "graph_export" => {
            let mut args = vec!["graph".to_string()];
            positional_path(&mut args, params);
            flag(&mut args, params, "format", "format");
            flag(&mut args, params, "language", "language");
            flag(&mut args, params, "kind", "kind");
            flag(&mut args, params, "graph", "graph");
            Some(args)
        }
        "path" => {
            let mut args = vec!["path".to_string()];
            if let Some(source) = arg(params, "source") {
                args.push(source);
            }
            if let Some(target) = arg(params, "target") {
                args.push(target);
            }
            positional_path(&mut args, params);
            flag(&mut args, params, "max_depth", "max-depth");
            flag(&mut args, params, "graph", "graph");
            Some(args)
        }
        "callers" | "callees" | "refs" => Some(symbol_query(name, params)),
        "deps" | "impact" | "dependents" => Some(target_query(name, params)),
        _ => None,
    }
}

fn run_cli(args: &[String]) -> Value {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(err) => {
            return json!({
                "content": [{"type": "text", "text": format!("cannot locate tracers binary: {err}")}],
                "isError": true
            });
        }
    };
    match Command::new(exe).args(args).output() {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if output.status.success() {
                let text = if stdout.is_empty() { stderr } else { stdout };
                json!({"content": [{"type": "text", "text": text}]})
            } else {
                json!({
                    "content": [{"type": "text", "text": stderr}],
                    "isError": true
                })
            }
        }
        Err(err) => json!({
            "content": [{"type": "text", "text": format!("failed to run tracers: {err}")}],
            "isError": true
        }),
    }
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    })
}

fn str_prop(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

fn annotations(read_only: bool, destructive: bool, idempotent: bool, open_world: bool) -> Value {
    json!({
        "readOnlyHint": read_only,
        "destructiveHint": destructive,
        "idempotentHint": idempotent,
        "openWorldHint": open_world
    })
}

fn tools_list() -> Value {
    let symbol_props = json!({
        "symbol": str_prop("Symbol selector (ID, qualified name, or short name)"),
        "path": str_prop("Repository path to scan (defaults to current directory)"),
        "max_depth": json!({"type": "integer", "description": "Maximum traversal depth"}),
        "max_results": json!({"type": "integer", "description": "Maximum number of results"}),
        "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
    });
    let target_props = json!({
        "target": str_prop("Target symbol or file"),
        "path": str_prop("Repository path to scan (defaults to current directory)"),
        "max_depth": json!({"type": "integer", "description": "Maximum traversal depth"}),
        "max_results": json!({"type": "integer", "description": "Maximum number of results"}),
        "graph": str_prop("Load the graph from an exported JSON file instead of rescanning"),
        "transitive": json!({"type": "boolean", "description": "Include transitive dependencies (deps only)"})
    });
    let path_props = json!({
        "path": str_prop("Repository path to scan (defaults to current directory)"),
        "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
    });
    let mut tools = json!([
        {"name": "stats", "description": "Report graph statistics for a repository", "inputSchema": schema(path_props.clone(), &[])},
        {"name": "languages", "description": "List supported programming languages", "inputSchema": schema(json!({}), &[])},
        {"name": "frameworks", "description": "Report detected frameworks in the repository", "inputSchema": schema(path_props.clone(), &[])},
        {"name": "validate", "description": "Validate a repository scan and report diagnostics", "inputSchema": schema(path_props.clone(), &[])},
        {"name": "cycles", "description": "Detect dependency cycles in the repository graph", "inputSchema": schema(path_props.clone(), &[])},
        {"name": "roots", "description": "List callable symbols with no incoming call edges", "inputSchema": schema(json!({
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "max_results": json!({"type": "integer", "description": "Maximum number of results"}),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &[])},
        {"name": "graph_export", "description": "Export the repository graph (JSON or DOT)", "inputSchema": schema(json!({
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "format": str_prop("Output format: json or dot"),
            "language": str_prop("Filter by language"),
            "kind": str_prop("Filter by node kind (comma-separated)"),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &[])},
        {"name": "callers", "description": "Display callers of a symbol", "inputSchema": schema(symbol_props.clone(), &["symbol"])},
        {"name": "callees", "description": "Display callees of a symbol", "inputSchema": schema(symbol_props.clone(), &["symbol"])},
        {"name": "refs", "description": "List references to a symbol", "inputSchema": schema(symbol_props.clone(), &["symbol"])},
        {"name": "deps", "description": "Display dependencies of a target", "inputSchema": schema(target_props.clone(), &["target"])},
        {"name": "impact", "description": "Display impact analysis for a target", "inputSchema": schema(target_props.clone(), &["target"])},
        {"name": "dependents", "description": "Display symbols and files that depend on a target", "inputSchema": schema(target_props.clone(), &["target"])},
        {"name": "path", "description": "Find a path between two symbols", "inputSchema": schema(json!({
            "source": str_prop("Source symbol"),
            "target": str_prop("Target symbol"),
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "max_depth": json!({"type": "integer", "description": "Maximum traversal depth"}),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &["source", "target"])},
        {"name": "communities", "description": "Detect communities (clusters of connected symbols)", "inputSchema": schema(json!({
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "limit": json!({"type": "integer", "description": "Maximum communities to show"}),
            "min_size": json!({"type": "integer", "description": "Minimum community size"}),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &[])},
        {"name": "hubs", "description": "List the most connected nodes (god nodes / hubs)", "inputSchema": schema(json!({
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "limit": json!({"type": "integer", "description": "Maximum number of results"}),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &[])},
        {"name": "hotspots", "description": "Report coupling hotspots: symbol fan-in/out and file dependencies", "inputSchema": schema(json!({
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "limit": json!({"type": "integer", "description": "Maximum results per section"}),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &[])},
        {"name": "explain", "description": "Explain a symbol: metadata, community, degree breakdown, neighbours", "inputSchema": schema(json!({
            "symbol": str_prop("Symbol selector (ID, qualified name, or short name)"),
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &["symbol"])},
        {"name": "diagnose", "description": "Evaluate architecture rules and report findings (CI gate via --fail-on on the CLI)", "inputSchema": schema(json!({
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "min_severity": str_prop("Only show findings at or above this severity (info|warning|error)"),
            "format": str_prop("Output format: text, json, or sarif"),
            "limit": json!({"type": "integer", "description": "Maximum number of findings"}),
            "layers": str_prop("Ordered layer rules, comma-separated name=path-prefix pairs"),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &[])},
        {"name": "report", "description": "Generate a Markdown architecture report", "inputSchema": schema(json!({
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &[])},
        {"name": "affected", "description": "Report static impact of files changed relative to a git ref", "inputSchema": schema(json!({
            "path": str_prop("Repository path to scan (defaults to current directory)"),
            "base": str_prop("Git ref to compare the working tree against (default HEAD)"),
            "max_depth": json!({"type": "integer", "description": "Maximum traversal depth"}),
            "max_results": json!({"type": "integer", "description": "Maximum dependents shown per file"}),
            "graph": str_prop("Load the graph from an exported JSON file instead of rescanning")
        }), &[])}
    ]);
    // Every tool is a pure read of the local repository graph: it never
    // writes files, mutates state, or reaches the network.
    let hints = annotations(true, false, true, false);
    for tool in tools.as_array_mut().expect("tools array") {
        tool["annotations"] = hints.clone();
    }
    json!({"tools": tools})
}

/// Human-readable display title derived from the tool name
/// (`pick_meal` -> `Pick Meal`). MCP hosts show `title` in pickers.
fn titleize(name: &str) -> String {
    name.split(['_', '-'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn with_titles(mut result: Value) -> Value {
    if let Some(tools) = result["tools"].as_array_mut() {
        for tool in tools {
            if tool.get("title").is_none() {
                if let Some(name) = tool["name"].as_str() {
                    tool["title"] = json!(titleize(name));
                }
            }
        }
    }
    result
}

fn handle_request(request: &Value) -> Option<Value> {
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let has_id = request.get("id").is_some();

    let result = match method {
        "initialize" => json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": SERVER_INFO, "version": env!("CARGO_PKG_VERSION")}
        }),
        "ping" => Value::Null,
        "tools/list" => with_titles(tools_list()),
        "tools/call" => {
            let params = request.get("params").cloned().unwrap_or(Value::Null);
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            crate::cli::querylog::record("mcp", name, arguments.clone());
            match build_args(name, &arguments) {
                Some(args) => run_cli(&args),
                None => json!({
                    "content": [{"type": "text", "text": format!("Unknown tool: {name}")}],
                    "isError": true
                }),
            }
        }
        _ => {
            if !has_id {
                return None;
            }
            return Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32601, "message": format!("Method not found: {method}")}
            }));
        }
    };

    if !has_id {
        return None;
    }
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Run the MCP server on stdin/stdout until EOF.
/// Run the MCP server over streamable HTTP on `addr` until the process exits.
/// `token` (when set) requires `Authorization: Bearer <token>` on every request.
pub fn run_http(addr: &str, token: Option<String>) -> std::io::Result<()> {
    crate::mcp_http::serve(addr, token, |body: &str| {
        match serde_json::from_str::<Value>(body) {
            Ok(request) => {
                handle_request(&request).and_then(|response| serde_json::to_string(&response).ok())
            }
            Err(err) => Some(
                serde_json::to_string(&json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {"code": -32700, "message": format!("Parse error: {err}")}
                }))
                .unwrap_or_default(),
            ),
        }
    })
}

pub fn run() -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();

    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(trimmed) {
            Ok(request) => {
                if let Some(response) = handle_request(&request) {
                    writeln!(stdout, "{}", serde_json::to_string(&response)?)?;
                    stdout.flush()?;
                }
            }
            Err(err) => {
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {"code": -32700, "message": format!("Parse error: {err}")}
                });
                writeln!(stdout, "{}", serde_json::to_string(&response)?)?;
                stdout.flush()?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_list_declares_all_tools_with_four_hints() {
        let list = tools_list();
        let tools = list["tools"].as_array().expect("tools array");
        let mut names: Vec<&str> = tools
            .iter()
            .map(|tool| tool["name"].as_str().expect("tool name"))
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "affected",
                "callees",
                "callers",
                "communities",
                "cycles",
                "dependents",
                "deps",
                "diagnose",
                "explain",
                "frameworks",
                "graph_export",
                "hotspots",
                "hubs",
                "impact",
                "languages",
                "path",
                "refs",
                "report",
                "roots",
                "stats",
                "validate",
            ]
        );
        for tool in tools {
            let name = tool["name"].as_str().expect("tool name");
            let hints = &tool["annotations"];
            for (hint, expected) in [
                ("readOnlyHint", true),
                ("destructiveHint", false),
                ("idempotentHint", true),
                ("openWorldHint", false),
            ] {
                assert_eq!(
                    hints.get(hint),
                    Some(&Value::Bool(expected)),
                    "{name} annotation {hint}: {hints}"
                );
            }
        }
    }

    #[test]
    fn annotations_serialize_with_camel_case_keys() {
        let hints = annotations(true, false, true, false);
        assert_eq!(hints["readOnlyHint"], json!(true));
        assert_eq!(hints["destructiveHint"], json!(false));
        assert_eq!(hints["idempotentHint"], json!(true));
        assert_eq!(hints["openWorldHint"], json!(false));
    }
}
