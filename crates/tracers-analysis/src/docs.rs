//! Non-code document ingest: Markdown/plain-text files become `document`
//! nodes with two kinds of edges:
//!
//! - `references` edges between documents for Markdown links
//!   (`[text](other.md)`, `[[wiki]]`) that resolve inside the scanned tree.
//! - `references` edges from a document to code symbols when a symbol
//!   index (`--symbols graph.json`) is supplied: backtick-quoted mentions
//!   like `` `Graph.stats` `` are matched by qualified name first, then by
//!   unique symbol name. Unmatched or ambiguous mentions get an explicit
//!   `unresolved:markdown:<name>` placeholder — never a silent guess.
//!
//! The resulting graph merges cleanly with a code scan via `tracers merge`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::error::{AnalysisError, Result};
use tracers_core::edge::{Edge, EdgeKind, ResolutionOrigin, ResolutionStatus};
use tracers_core::graph::{Graph, repository_node};
use tracers_core::language::Language;
use tracers_core::node::{Node, NodeKind};

const DOC_EXTENSIONS: &[&str] = &[
    "md", "markdown", "txt", "rst", "adoc", "asciidoc", "org", "ipynb", "yaml", "yml",
];
pub(crate) const IGNORED_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "target",
    "node_modules",
    ".tracers",
    "dist",
    "build",
    ".next",
    ".venv",
    "venv",
    "__pycache__",
];

/// Result of a document scan.
pub struct DocGraph {
    pub graph: Graph,
    /// Number of document files ingested.
    pub documents: usize,
    /// Number of intra-document-set link edges emitted.
    pub links: usize,
    /// Number of symbol-mention edges emitted (resolved + unresolved).
    pub mentions: usize,
    /// SQL tables/enums ingested from `.sql` files.
    pub sql_tables: usize,
    pub sql_enums: usize,
}

struct DocFile {
    /// Path relative to the scan root, POSIX separators.
    rel: String,
    /// Absolute path on disk.
    abs: PathBuf,
    /// Node ID (`document:<rel>`).
    node_id: String,
    /// Display name: first heading/title line, else the file stem.
    title: String,
    /// Markdown language for `.md`/`.markdown`, Markdown anyway for text.
    language: Language,
    /// Source format tag stored in node metadata (`markdown`, `asciidoc`,
    /// `org`, `ipynb`, `yaml`, `text`).
    format: &'static str,
}

/// Recursively collect document files under `root`.
fn collect_docs(root: &Path) -> Result<Vec<DocFile>> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|e| AnalysisError::Read {
            path: dir.display().to_string(),
            message: e.to_string(),
        })?;
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') && path.is_dir() {
                continue;
            }
            if path.is_dir() {
                if IGNORED_DIRS.contains(&name.as_ref()) {
                    continue;
                }
                stack.push(path);
                continue;
            }
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !DOC_EXTENSIONS.contains(&ext.as_str()) {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let format = match ext.as_str() {
                "adoc" | "asciidoc" => "asciidoc",
                "org" => "org",
                "ipynb" => "ipynb",
                "yaml" | "yml" => "yaml",
                "txt" | "rst" => "text",
                _ => "markdown",
            };
            let content = doc_text(&path, &ext);
            let title = doc_title(&content, format).unwrap_or_else(|| {
                path.file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| rel.clone())
            });
            files.push(DocFile {
                node_id: format!("document:{rel}"),
                rel,
                abs: path,
                title,
                language: Language::Markdown,
                format,
            });
        }
    }
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(files)
}

/// Read a document's text content. Jupyter notebooks (`.ipynb`) are JSON —
/// markdown cell sources are concatenated so links/mentions inside cells
/// are visible; code cells contribute their `#` comments as plain text.
fn doc_text(path: &Path, ext: &str) -> String {
    let raw = std::fs::read_to_string(path).unwrap_or_default();
    if ext != "ipynb" {
        return raw;
    }
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return raw;
    };
    let mut out = String::new();
    if let Some(cells) = json.get("cells").and_then(|c| c.as_array()) {
        for cell in cells {
            let cell_type = cell.get("cell_type").and_then(|t| t.as_str()).unwrap_or("");
            if cell_type != "markdown" && cell_type != "code" {
                continue;
            }
            let source = cell
                .get("source")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let text = match &source {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Array(lines) => lines
                    .iter()
                    .filter_map(|l| l.as_str())
                    .collect::<Vec<_>>()
                    .join(""),
                _ => continue,
            };
            if cell_type == "code" {
                // Only `#` comment lines carry prose.
                for line in text.lines() {
                    let t = line.trim_start();
                    if let Some(rest) = t.strip_prefix('#') {
                        if !rest.starts_with('#') {
                            out.push_str(rest);
                            out.push('\n');
                        }
                    }
                }
            } else {
                out.push_str(&text);
                out.push('\n');
            }
        }
    }
    out
}

/// First title-ish line per format: `# ` markdown, `= ` asciidoc,
/// `#+TITLE:`/`* ` org-mode, `title:`/`name:` yaml, else `# ` anywhere.
fn doc_title(content: &str, format: &str) -> Option<String> {
    for line in content.lines() {
        let t = line.trim();
        let title = match format {
            "asciidoc" => t.strip_prefix("= "),
            "org" => t
                .strip_prefix("#+TITLE:")
                .map(str::trim)
                .or_else(|| t.strip_prefix("* ").map(str::trim)),
            "yaml" => t
                .strip_prefix("title:")
                .or_else(|| t.strip_prefix("name:"))
                .map(|v| v.trim().trim_matches('"').trim_matches('\'')),
            _ => t.strip_prefix("# "),
        };
        if let Some(t) = title {
            let t = t.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

/// Normalize a relative link target against the document's directory.
/// Returns the normalized repo-relative-style path (may contain `..`).
fn resolve_link(doc_rel: &str, target: &str) -> Option<String> {
    let target = target.split('#').next().unwrap_or(target).trim();
    if target.is_empty()
        || target.starts_with("http://")
        || target.starts_with("https://")
        || target.starts_with("mailto:")
        || target.starts_with("tel:")
        || target.starts_with("data:")
    {
        return None;
    }
    let base = Path::new(doc_rel).parent().unwrap_or(Path::new(""));
    let joined = base.join(target);
    // Normalize `.`/`..` segments lexically.
    let mut parts: Vec<&str> = Vec::new();
    for seg in joined.components() {
        match seg {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::Normal(s) => parts.push(s.to_str()?),
            _ => {}
        }
    }
    Some(parts.join("/"))
}

/// Extract Markdown link targets and `[[wiki]]` targets from content.
fn extract_links(content: &str) -> Vec<String> {
    let mut links = Vec::new();
    let bytes = content.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // `[text](target)` — find `](` then read to `)`.
        if bytes[i] == b']' && i + 1 < bytes.len() && bytes[i + 1] == b'(' {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j] != b')' && bytes[j] != b'\n' {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b')' {
                links.push(content[i + 2..j].to_string());
            }
            i = j;
        }
        // `[[target]]` (Markdown wiki / org-mode); org `[[target][desc]]`
        // keeps only the target half.
        if bytes[i] == b'[' && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            if let Some(end) = content[i + 2..].find("]]") {
                let inner = &content[i + 2..i + 2 + end];
                let target = inner.split("][").next().unwrap_or(inner);
                links.push(target.to_string());
                i += 2 + end + 2;
                continue;
            }
        }
        // AsciiDoc `link:target[label]` / `link:target[]`.
        if content[i..].starts_with("link:") {
            let rest = &content[i + 5..];
            if let Some(end) = rest.find(']') {
                let target = rest[..end].trim();
                if !target.is_empty() && !target.contains(char::is_whitespace) {
                    links.push(target.to_string());
                }
                i += 5 + end;
                continue;
            }
        }
        i += 1;
    }
    links
}

/// Extract file-path-looking scalars from YAML-ish lines (`key: path`,
/// `- path`, `key: "path"`). Only used to resolve against the document
/// set — never emits placeholders.
fn extract_yaml_file_refs(content: &str) -> Vec<String> {
    const EXTS: &[&str] = &[
        "md", "markdown", "adoc", "asciidoc", "org", "txt", "rst", "yaml", "yml", "json", "toml",
        "ipynb",
    ];
    let mut out = Vec::new();
    for line in content.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        // Take the scalar after `:` or a leading `- `.
        let scalar = t
            .split_once(':')
            .map(|(_, v)| v.trim())
            .or_else(|| t.strip_prefix("- ").map(str::trim))
            .unwrap_or("");
        let scalar = scalar.trim_matches('"').trim_matches('\'').trim();
        if scalar.is_empty() || scalar.contains(char::is_whitespace) {
            continue;
        }
        if let Some((_, ext)) = scalar.rsplit_once('.') {
            if EXTS.contains(&ext.to_lowercase().as_str()) {
                out.push(scalar.to_string());
            }
        }
    }
    out
}

/// Extract backtick-quoted mention candidates: `` `Name` ``, `` `Type.method` ``,
/// `` `Type::method` ``. Returns normalized mention strings.
fn extract_mentions(content: &str) -> Vec<String> {
    let mut mentions = Vec::new();
    let mut rest = content;
    while let Some(start) = rest.find('`') {
        rest = &rest[start + 1..];
        let Some(end) = rest.find('`') else { break };
        let span = rest[..end].trim();
        rest = &rest[end + 1..];
        // Single-line, identifier-ish spans only.
        if span.contains('\n') || span.contains(' ') {
            continue;
        }
        let valid = span
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && span.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '<' | '>' | '[' | ']')
            });
        if valid && span.len() <= 200 {
            mentions.push(span.to_string());
        }
    }
    mentions
}

/// Build name/qualified-name indexes over a code graph for mention matching.
struct SymbolIndex {
    by_qualified: BTreeMap<String, String>,
    by_name: BTreeMap<String, Vec<String>>,
}

impl SymbolIndex {
    fn new(graph: &Graph) -> Self {
        let mut by_qualified = BTreeMap::new();
        let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for node in graph.nodes() {
            if !matches!(
                node.kind,
                NodeKind::Function
                    | NodeKind::Method
                    | NodeKind::Constructor
                    | NodeKind::Class
                    | NodeKind::Struct
                    | NodeKind::Interface
                    | NodeKind::Trait
                    | NodeKind::Enum
                    | NodeKind::Type
                    | NodeKind::Property
                    | NodeKind::Constant
            ) {
                continue;
            }
            if let Some(qn) = &node.qualified_name {
                by_qualified.insert(qn.clone(), node.id.clone());
            }
            by_name
                .entry(node.name.clone())
                .or_default()
                .push(node.id.clone());
        }
        for ids in by_name.values_mut() {
            ids.sort();
            ids.dedup();
        }
        Self {
            by_qualified,
            by_name,
        }
    }

    /// Qualified-only resolution for unquoted prose mentions: exact
    /// `Type.method`/`module.path` matches, no bare-name fallback (prose
    /// is too noisy for name guessing).
    fn resolve_qualified(&self, mention: &str) -> Option<String> {
        if let Some(id) = self.by_qualified.get(mention) {
            return Some(id.clone());
        }
        let normalized = mention.replace("::", ".");
        if normalized != mention {
            return self.by_qualified.get(&normalized).cloned();
        }
        None
    }

    /// Resolve a mention to (target_node_id, status).
    fn resolve(&self, mention: &str) -> (String, ResolutionStatus) {
        // Exact qualified-name match first.
        if let Some(id) = self.by_qualified.get(mention) {
            return (id.clone(), ResolutionStatus::ResolvedInternal);
        }
        // `Type.method` / `Type::method` → try qualified forms.
        let normalized = mention.replace("::", ".");
        if normalized != mention {
            if let Some(id) = self.by_qualified.get(&normalized) {
                return (id.clone(), ResolutionStatus::ResolvedInternal);
            }
        }
        // Last segment name match.
        let name = normalized.rsplit('.').next().unwrap_or(&normalized);
        match self.by_name.get(name) {
            Some(ids) if ids.len() == 1 => (ids[0].clone(), ResolutionStatus::ResolvedInternal),
            Some(_) => (unresolved_placeholder(mention), ResolutionStatus::Ambiguous),
            None => (
                unresolved_placeholder(mention),
                ResolutionStatus::Unresolved,
            ),
        }
    }
}

/// Whether a backtick span plausibly names a code symbol rather than a
/// plain word: qualified (`A.b`, `A::b`), capitalized, snake_case, or
/// containing generics/brackets. File names (`rustfmt.toml`, `x.md`)
/// are excluded.
fn looks_like_symbol(mention: &str) -> bool {
    const FILE_EXTS: &[&str] = &[
        "md", "markdown", "txt", "rst", "rs", "py", "go", "ts", "tsx", "js", "jsx", "java", "kt",
        "kts", "swift", "rb", "php", "c", "h", "cpp", "hpp", "cs", "scala", "dart", "sh", "toml",
        "json", "yaml", "yml", "lock", "cfg", "ini", "html", "css", "sql", "xml", "png", "svg",
    ];
    if let Some((_, ext)) = mention.rsplit_once('.') {
        if FILE_EXTS.contains(&ext.to_lowercase().as_str()) {
            return false;
        }
    }
    mention.contains("::")
        || mention.contains('.')
        || mention.contains('_')
        || mention.contains('<')
        || mention.chars().next().is_some_and(|c| c.is_uppercase())
}

/// Extract qualified-name tokens from prose (`Graph.stats`, `mod::func`)
/// — deterministic "semantic-ish" edges without an LLM. Only tokens with
/// an explicit `.`/`::` separator qualify; callers resolve them against
/// the qualified-name index and drop misses.
fn extract_prose_qualified(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        // Trim trailing sentence punctuation (`Graph.stats.`).
        let tok = cur.trim_end_matches(['.', ':', ',', ';', '!', '?', ')', ']', '"', '\'']);
        let tok = tok.trim_start_matches(['(', '[', '"', '\'']);
        let norm = tok.replace("::", ".");
        let segments: Vec<&str> = norm.split('.').collect();
        if segments.len() >= 2 {
            let segments_ok = segments
                .iter()
                .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
            if segments_ok && tok.len() <= 200 {
                out.push(tok.to_string());
            }
        }
        cur.clear();
    };
    for c in content.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':') {
            cur.push(c);
        } else {
            flush(&mut cur, &mut out);
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn unresolved_placeholder(mention: &str) -> String {
    let sanitized: String = mention
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("unresolved:markdown:{sanitized}")
}

/// Scan `root` for documents and build the graph. When `symbols` is given,
/// backtick mentions are resolved against that code graph.
pub fn graph_from_docs(root: &Path, symbols: Option<&Graph>) -> Result<DocGraph> {
    let docs = collect_docs(root)?;
    let mut graph = Graph::new();
    let repo_name = root
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "docs".to_string());
    let repo_node = repository_node(&repo_name);
    let repo_id = repo_node.id.clone();
    let _ = graph.add_node(repo_node);

    let doc_ids: BTreeSet<String> = docs.iter().map(|d| d.rel.clone()).collect();
    let symbol_index = symbols.map(SymbolIndex::new);
    let mut links = 0usize;
    let mut mentions = 0usize;
    let mut placeholder_kinds: BTreeMap<String, NodeKind> = BTreeMap::new();

    for doc in &docs {
        let mut node = Node::new(&doc.node_id, NodeKind::Document, &doc.title)
            .with_file(&doc.rel)
            .with_language(doc.language)
            .with_qualified_name(&doc.rel);
        node.metadata
            .insert("format".to_string(), doc.format.to_string());
        let _ = graph.add_node(node);
        let _ = graph.add_edge(Edge::new(
            &repo_id,
            &doc.node_id,
            EdgeKind::Contains,
            ResolutionStatus::ResolvedInternal,
            ResolutionOrigin::Syntax,
        ));

        let ext = doc
            .abs
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let content = doc_text(&doc.abs, &ext);

        // Doc → doc links.
        for target in extract_links(&content) {
            let Some(resolved) = resolve_link(&doc.rel, &target) else {
                continue;
            };
            if !doc_ids.contains(&resolved) {
                continue;
            }
            let target_id = format!("document:{resolved}");
            let _ = graph.add_edge(Edge::new(
                &doc.node_id,
                &target_id,
                EdgeKind::References,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Syntax,
            ));
            links += 1;
        }

        // YAML/config file references (`extends: base.yaml`, `source: a.md`).
        if doc.format == "yaml" {
            for target in extract_yaml_file_refs(&content) {
                let Some(resolved) = resolve_link(&doc.rel, &target) else {
                    continue;
                };
                if !doc_ids.contains(&resolved) {
                    continue;
                }
                let target_id = format!("document:{resolved}");
                let _ = graph.add_edge(Edge::new(
                    &doc.node_id,
                    &target_id,
                    EdgeKind::References,
                    ResolutionStatus::ResolvedInternal,
                    ResolutionOrigin::Syntax,
                ));
                links += 1;
            }
        }

        // Symbol mentions (only with a symbol index).
        if let Some(index) = &symbol_index {
            let mut seen: BTreeSet<String> = BTreeSet::new();
            for mention in extract_mentions(&content) {
                if !seen.insert(mention.clone()) || !looks_like_symbol(&mention) {
                    continue;
                }
                let (target, status) = index.resolve(&mention);
                if status != ResolutionStatus::ResolvedInternal {
                    placeholder_kinds
                        .entry(target.clone())
                        .or_insert(NodeKind::Unknown);
                }
                let _ = graph.add_edge(Edge::new(
                    &doc.node_id,
                    &target,
                    EdgeKind::References,
                    status,
                    ResolutionOrigin::Heuristic,
                ));
                mentions += 1;
            }

            // Unquoted qualified mentions (`Graph.stats` in prose): only
            // exact qualified-name hits emit edges — prose is too noisy
            // for bare-name guessing, and misses stay silent rather than
            // becoming placeholder nodes.
            for mention in extract_prose_qualified(&content) {
                if !seen.insert(mention.clone()) {
                    continue;
                }
                if let Some(target) = index.resolve_qualified(&mention) {
                    let _ = graph.add_edge(Edge::new(
                        &doc.node_id,
                        &target,
                        EdgeKind::References,
                        ResolutionStatus::ResolvedInternal,
                        ResolutionOrigin::Heuristic,
                    ));
                    mentions += 1;
                }
            }
        }
    }

    // SQL schema files (`.sql`) — CREATE TABLE/TYPE nodes with FK and
    // column-type edges. Same graph so `tracers merge` unifies everything.
    let (tables, enums) = crate::sql::add_sql_schema(&mut graph, root);

    // Placeholder nodes for unresolved/ambiguous mentions.
    for (node_id, kind) in placeholder_kinds {
        let name = node_id.rsplit(':').next().unwrap_or(&node_id).to_string();
        let node = Node::new(&node_id, kind, name).with_language(Language::Markdown);
        let _ = graph.add_node(node);
    }

    Ok(DocGraph {
        graph,
        documents: docs.len(),
        links,
        mentions,
        sql_tables: tables,
        sql_enums: enums,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracers_core::node::NodeKind;

    fn write_docs(dir: &Path) {
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join("index.md"),
            "# Index\n\nSee [the guide](sub/guide.md) and `Graph.stats`.\n\nAlso `tracers` and `rustfmt.toml`.\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("sub/guide.md"),
            "# Guide\n\nBack to [index](../index.md).\n\nUses `add_node` and `Missing.symbol`.\n",
        )
        .unwrap();
        std::fs::write(dir.join("notes.txt"), "plain text `SomeType`\n").unwrap();
    }

    #[test]
    fn document_nodes_and_links() {
        let dir = tempfile::tempdir().unwrap();
        write_docs(dir.path());
        let result = graph_from_docs(dir.path(), None).unwrap();
        assert_eq!(result.documents, 3);
        assert_eq!(result.links, 2);
        assert!(result.graph.node("document:index.md").is_some());
        assert_eq!(
            result.graph.node("document:index.md").unwrap().kind,
            NodeKind::Document
        );
        // index -> guide, guide -> index
        let edges: Vec<_> = result
            .graph
            .edges()
            .iter()
            .filter(|e| e.kind == EdgeKind::References)
            .collect();
        assert!(
            edges
                .iter()
                .any(|e| e.source == "document:index.md" && e.target == "document:sub/guide.md")
        );
        assert!(
            edges
                .iter()
                .any(|e| e.source == "document:sub/guide.md" && e.target == "document:index.md")
        );
    }

    #[test]
    fn mentions_resolve_against_symbol_graph() {
        let dir = tempfile::tempdir().unwrap();
        write_docs(dir.path());

        // Minimal code graph: a `Graph` struct with a `stats` method.
        let mut code = Graph::new();
        let _ = code.add_node(
            Node::new("struct:x.rs::Graph", NodeKind::Struct, "Graph").with_qualified_name("Graph"),
        );
        let _ = code.add_node(
            Node::new("method:x.rs::Graph.stats", NodeKind::Method, "stats")
                .with_qualified_name("Graph.stats"),
        );
        let _ = code.add_node(
            Node::new("function:y.rs::add_node", NodeKind::Function, "add_node")
                .with_qualified_name("add_node"),
        );

        let result = graph_from_docs(dir.path(), Some(&code)).unwrap();
        let edges: Vec<_> = result
            .graph
            .edges()
            .iter()
            .filter(|e| e.kind == EdgeKind::References && e.origin == ResolutionOrigin::Heuristic)
            .collect();
        // `Graph.stats` resolves by qualified name.
        assert!(edges.iter().any(|e| e.target == "method:x.rs::Graph.stats"
            && e.status == ResolutionStatus::ResolvedInternal));
        // `add_node` resolves by unique name.
        assert!(edges.iter().any(|e| e.target == "function:y.rs::add_node"
            && e.status == ResolutionStatus::ResolvedInternal));
        // `SomeType`/`Missing.symbol` stay explicitly unresolved.
        assert!(
            edges
                .iter()
                .any(|e| e.target.starts_with("unresolved:markdown:")
                    && e.status == ResolutionStatus::Unresolved)
        );
        // Filtered noise: `tracers` and `rustfmt.toml` produce no edges.
        assert!(
            !edges
                .iter()
                .any(|e| e.target.contains("tracers") || e.target.contains("rustfmt"))
        );
    }

    #[test]
    fn link_resolution_normalizes() {
        assert_eq!(
            resolve_link("a/b.md", "../c.md#section").as_deref(),
            Some("c.md")
        );
        assert_eq!(resolve_link("a/b.md", "c.md").as_deref(), Some("a/c.md"));
        assert_eq!(resolve_link("a.md", "https://x.com").as_deref(), None);
        assert_eq!(resolve_link("a.md", "#anchor").as_deref(), None);
    }

    #[test]
    fn symbol_filter() {
        assert!(looks_like_symbol("Graph.stats"));
        assert!(looks_like_symbol("add_node"));
        assert!(looks_like_symbol("SomeType"));
        assert!(!looks_like_symbol("tracers"));
        assert!(!looks_like_symbol("rustfmt.toml"));
        assert!(!looks_like_symbol("README.md"));
    }
}
