//! Ingest external semantic indexes (SCIP) into the graph.
//!
//! SCIP (`scip-code`) is a protobuf index format emitted by precise indexers
//! for Rust, Go, TypeScript, Java, C# and others. This module contains a
//! minimal protobuf wire decoder (no `prost` dependency) plus the mapping
//! from SCIP documents/symbols/occurrences onto tracers nodes and edges.
//!
//! Symbol occurrences with the `Definition` role mark where a symbol is
//! defined; all other occurrences become `references` (or `imports`) edges
//! from the nearest enclosing definition. Symbols referenced but not defined
//! anywhere in the index become `external_symbol` nodes, matching the
//! unresolved-edge convention used by repository scans.

use std::collections::{BTreeMap, BTreeSet};

use tracers_core::edge::{Edge, EdgeKind, ResolutionOrigin, ResolutionStatus};
use tracers_core::graph::{Graph, repository_node};
use tracers_core::id;
use tracers_core::language::Language;
use tracers_core::location::{Position, SourceRange};
use tracers_core::node::{Node, NodeKind};

// ---------------------------------------------------------------------------
// Protobuf wire decoding
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum Wire {
    Varint(u64),
    Bytes(Vec<u8>),
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u64, String> {
    let mut result = 0u64;
    let mut shift = 0u32;
    loop {
        let byte = *buf.get(*pos).ok_or("truncated varint")?;
        *pos += 1;
        result |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
        if shift >= 64 {
            return Err("varint overflow".to_string());
        }
    }
}

/// Decode a protobuf message into `(field_number, wire_value)` pairs.
fn fields(buf: &[u8]) -> Result<Vec<(u32, Wire)>, String> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < buf.len() {
        let key = read_varint(buf, &mut pos)?;
        let field = (key >> 3) as u32;
        let wire_type = (key & 0x7) as u8;
        let value = match wire_type {
            0 => Some(Wire::Varint(read_varint(buf, &mut pos)?)),
            1 => {
                pos += 8;
                None
            }
            2 => {
                let len = read_varint(buf, &mut pos)? as usize;
                let bytes = buf
                    .get(pos..pos + len)
                    .ok_or("truncated length-delimited field")?;
                pos += len;
                Some(Wire::Bytes(bytes.to_vec()))
            }
            5 => {
                pos += 4;
                None
            }
            other => return Err(format!("unsupported wire type {other}")),
        };
        if let Some(value) = value {
            out.push((field, value));
        }
    }
    Ok(out)
}

fn str_field(msg: &[(u32, Wire)], n: u32) -> Option<String> {
    msg.iter().find_map(|(f, w)| {
        if *f == n {
            if let Wire::Bytes(b) = w {
                return Some(String::from_utf8_lossy(b).into_owned());
            }
        }
        None
    })
}

fn varint_field(msg: &[(u32, Wire)], n: u32) -> Option<u64> {
    msg.iter().find_map(|(f, w)| {
        if *f == n {
            if let Wire::Varint(v) = w {
                return Some(*v);
            }
        }
        None
    })
}

fn bytes_fields(msg: &[(u32, Wire)], n: u32) -> Vec<&[u8]> {
    msg.iter()
        .filter_map(|(f, w)| {
            if *f == n {
                if let Wire::Bytes(b) = w {
                    return Some(b.as_slice());
                }
            }
            None
        })
        .collect()
}

// ---------------------------------------------------------------------------
// SCIP model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScipRange {
    pub start_line: u32,
    pub start_char: u32,
    pub end_line: u32,
    pub end_char: u32,
}

impl ScipRange {
    fn contains(&self, other: &ScipRange) -> bool {
        (self.start_line, self.start_char) <= (other.start_line, other.start_char)
            && (other.end_line, other.end_char) <= (self.end_line, self.end_char)
    }

    fn span(&self) -> usize {
        let start = (self.start_line as usize) * 1_000_000 + self.start_char as usize;
        let end = (self.end_line as usize) * 1_000_000 + self.end_char as usize;
        end.saturating_sub(start)
    }

    fn into_source_range(self, position_encoding: PositionEncoding) -> SourceRange {
        // SCIP positions are 0-based; tracers SourceRange is 1-based lines.
        let (sc, ec) = match position_encoding {
            PositionEncoding::Utf16 => (self.start_char, self.end_char),
            _ => (self.start_char, self.end_char),
        };
        SourceRange::new(
            Position::new(self.start_line + 1, sc, 0),
            Position::new(self.end_line + 1, ec, 0),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionEncoding {
    Unspecified,
    Utf8,
    Utf16,
    Utf32,
}

#[derive(Debug, Clone)]
pub struct ScipRelationship {
    pub symbol: String,
    pub is_reference: bool,
    pub is_implementation: bool,
    pub is_type_definition: bool,
    pub is_definition: bool,
}

#[derive(Debug, Clone)]
pub struct ScipSymbol {
    pub symbol: String,
    pub display_name: String,
    pub kind: u32,
    pub documentation: Vec<String>,
    pub relationships: Vec<ScipRelationship>,
    pub enclosing_symbol: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ScipOccurrence {
    pub symbol: String,
    pub roles: u32,
    pub range: Option<ScipRange>,
    pub enclosing_range: Option<ScipRange>,
}

impl ScipOccurrence {
    pub fn is_definition(&self) -> bool {
        self.roles & 0x1 != 0
    }
}

#[derive(Debug, Clone)]
pub struct ScipDocument {
    pub language: String,
    pub relative_path: String,
    pub occurrences: Vec<ScipOccurrence>,
    pub symbols: Vec<ScipSymbol>,
    pub position_encoding: PositionEncoding,
}

#[derive(Debug, Clone)]
pub struct ScipIndex {
    pub project_root: String,
    pub tool_name: String,
    pub documents: Vec<ScipDocument>,
    pub external_symbols: Vec<ScipSymbol>,
}

fn parse_range(bytes: &[u8], multi: bool) -> Option<ScipRange> {
    let msg = fields(bytes).ok()?;
    if multi {
        Some(ScipRange {
            start_line: varint_field(&msg, 1)? as u32,
            start_char: varint_field(&msg, 2)? as u32,
            end_line: varint_field(&msg, 3)? as u32,
            end_char: varint_field(&msg, 4)? as u32,
        })
    } else {
        Some(ScipRange {
            start_line: varint_field(&msg, 1)? as u32,
            start_char: varint_field(&msg, 2)? as u32,
            end_line: varint_field(&msg, 1)? as u32,
            end_char: varint_field(&msg, 3)? as u32,
        })
    }
}

fn parse_occurrence(bytes: &[u8]) -> Option<ScipOccurrence> {
    let msg = fields(bytes).ok()?;
    let mut range = None;
    let mut enclosing = None;
    for (f, w) in &msg {
        if let Wire::Bytes(b) = w {
            match f {
                8 => range = parse_range(b, false),
                9 => range = parse_range(b, true),
                10 => enclosing = parse_range(b, false),
                11 => enclosing = parse_range(b, true),
                _ => {}
            }
        }
    }
    // Fall back to the deprecated packed `range` field (1).
    if range.is_none() {
        if let Some(Wire::Bytes(packed)) = msg.iter().find(|(f, _)| *f == 1).map(|(_, w)| w) {
            let mut pos = 0usize;
            let mut nums = Vec::new();
            while pos < packed.len() {
                if let Ok(v) = read_varint(packed, &mut pos) {
                    nums.push(v as i32);
                } else {
                    break;
                }
            }
            range = match nums.as_slice() {
                [sl, sc, ec] => Some(ScipRange {
                    start_line: *sl as u32,
                    start_char: *sc as u32,
                    end_line: *sl as u32,
                    end_char: *ec as u32,
                }),
                [sl, sc, el, ec] => Some(ScipRange {
                    start_line: *sl as u32,
                    start_char: *sc as u32,
                    end_line: *el as u32,
                    end_char: *ec as u32,
                }),
                _ => None,
            };
        }
    }
    Some(ScipOccurrence {
        symbol: str_field(&msg, 2).unwrap_or_default(),
        roles: varint_field(&msg, 3).unwrap_or(0) as u32,
        range,
        enclosing_range: enclosing,
    })
}

fn parse_relationship(bytes: &[u8]) -> Option<ScipRelationship> {
    let msg = fields(bytes).ok()?;
    Some(ScipRelationship {
        symbol: str_field(&msg, 1).unwrap_or_default(),
        is_reference: varint_field(&msg, 2).unwrap_or(0) != 0,
        is_implementation: varint_field(&msg, 3).unwrap_or(0) != 0,
        is_type_definition: varint_field(&msg, 4).unwrap_or(0) != 0,
        is_definition: varint_field(&msg, 5).unwrap_or(0) != 0,
    })
}

fn parse_symbol(bytes: &[u8]) -> Option<ScipSymbol> {
    let msg = fields(bytes).ok()?;
    let relationships = bytes_fields(&msg, 4)
        .into_iter()
        .filter_map(parse_relationship)
        .collect();
    Some(ScipSymbol {
        symbol: str_field(&msg, 1).unwrap_or_default(),
        display_name: str_field(&msg, 6).unwrap_or_default(),
        kind: varint_field(&msg, 5).unwrap_or(0) as u32,
        documentation: bytes_fields(&msg, 3)
            .into_iter()
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .collect(),
        relationships,
        enclosing_symbol: str_field(&msg, 8),
    })
}

fn parse_document(bytes: &[u8]) -> Option<ScipDocument> {
    let msg = fields(bytes).ok()?;
    let position_encoding = match varint_field(&msg, 6).unwrap_or(0) {
        1 => PositionEncoding::Utf8,
        2 => PositionEncoding::Utf16,
        3 => PositionEncoding::Utf32,
        _ => PositionEncoding::Unspecified,
    };
    Some(ScipDocument {
        language: str_field(&msg, 4).unwrap_or_default(),
        relative_path: str_field(&msg, 1).unwrap_or_default(),
        occurrences: bytes_fields(&msg, 2)
            .into_iter()
            .filter_map(parse_occurrence)
            .collect(),
        symbols: bytes_fields(&msg, 3)
            .into_iter()
            .filter_map(parse_symbol)
            .collect(),
        position_encoding,
    })
}

/// Parse a SCIP index from its protobuf wire format.
pub fn parse_scip(bytes: &[u8]) -> Result<ScipIndex, String> {
    let top = fields(bytes)?;
    let mut project_root = String::new();
    let mut tool_name = String::new();
    let mut documents = Vec::new();
    let mut external_symbols = Vec::new();
    for (f, w) in &top {
        let Wire::Bytes(b) = w else { continue };
        match f {
            1 => {
                if let Ok(meta) = fields(b) {
                    project_root = str_field(&meta, 3).unwrap_or_default();
                    if let Some(Wire::Bytes(tool)) =
                        meta.iter().find(|(tf, _)| *tf == 2).map(|(_, w)| w)
                    {
                        if let Ok(tool_msg) = fields(tool) {
                            tool_name = str_field(&tool_msg, 1).unwrap_or_default();
                        }
                    }
                }
            }
            2 => {
                if let Some(doc) = parse_document(b) {
                    documents.push(doc);
                }
            }
            3 => {
                if let Some(sym) = parse_symbol(b) {
                    external_symbols.push(sym);
                }
            }
            _ => {}
        }
    }
    if documents.is_empty() && external_symbols.is_empty() {
        return Err("no SCIP documents found".to_string());
    }
    Ok(ScipIndex {
        project_root,
        tool_name,
        documents,
        external_symbols,
    })
}

// ---------------------------------------------------------------------------
// Graph construction
// ---------------------------------------------------------------------------

fn scip_kind(kind: u32) -> NodeKind {
    match kind {
        7 | 33 | 75 | 28 | 36 | 62 => NodeKind::Class,
        49 | 10 => NodeKind::Struct,
        21 | 42 | 20 => NodeKind::Interface,
        53 | 56 | 85 => NodeKind::Trait,
        11 | 59 => NodeKind::Enum,
        12 | 77 | 79 | 78 | 82 | 81 | 15 | 41 | 22 => NodeKind::Property,
        17 | 25 | 34 | 43 | 47 => NodeKind::Function,
        26 | 66 | 67 | 68 | 69 | 70 | 71 | 73 | 74 | 76 | 80 | 27 => NodeKind::Method,
        9 | 18 | 45 => NodeKind::Constructor,
        44 | 52 | 37 | 38 => NodeKind::Parameter,
        8 | 32 | 48 | 60 | 6 | 31 => NodeKind::Constant,
        61 => NodeKind::Variable,
        54 | 55 | 57 | 58 | 3 | 5 => NodeKind::Type,
        16 | 29 | 35 | 64 => NodeKind::Module,
        30 | 19 | 23 => NodeKind::Namespace,
        _ => NodeKind::Unknown,
    }
}

fn language_for(name: &str) -> Option<Language> {
    Language::parse_name(name)
}

/// Build a tracers [`Graph`] from a parsed SCIP index.
///
/// Symbol node IDs follow the canonical `<kind>:<path>::<qualified>` scheme
/// with the SCIP symbol string as the qualified name, so ingested nodes can
/// later be joined with repository scans via `tracers merge`.
pub fn graph_from_scip(index: &ScipIndex) -> Graph {
    let mut graph = Graph::new();
    let repo_name = if index.project_root.is_empty() {
        index.tool_name.clone()
    } else {
        index.project_root.clone()
    };
    let _ = graph.add_node(repository_node(if repo_name.is_empty() {
        "scip"
    } else {
        &repo_name
    }));

    // symbol string -> node id. SCIP `local ` symbols are document-scoped,
    // so their global key is prefixed with the document path.
    fn global_key(doc_path: &str, symbol: &str) -> String {
        if symbol.starts_with("local ") {
            format!("{doc_path}::{symbol}")
        } else {
            symbol.to_string()
        }
    }
    let mut symbol_node: BTreeMap<String, String> = BTreeMap::new();
    let mut defined_symbols: BTreeSet<String> = BTreeSet::new();
    // (doc path, symbol) -> node id for symbol nodes declared in a document.
    let mut doc_symbol_node: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut ordinals: BTreeMap<(NodeKind, String, String), u32> = BTreeMap::new();

    let mut file_language: BTreeMap<String, Language> = BTreeMap::new();
    for doc in &index.documents {
        let lang = language_for(&doc.language);
        if let Some(l) = lang {
            file_language.insert(doc.relative_path.clone(), l);
        }
    }

    // First definition occurrence per (doc, symbol) supplies the node range.
    // A separate map keeps the *extent* (enclosing_range, falling back to the
    // symbol's own range) used to attribute reference occurrences to their
    // enclosing symbol.
    let mut def_ranges: BTreeMap<(String, String), ScipRange> = BTreeMap::new();
    let mut def_extents: BTreeMap<(String, String), ScipRange> = BTreeMap::new();
    for doc in &index.documents {
        for occ in &doc.occurrences {
            if occ.is_definition() {
                if let Some(range) = occ.range {
                    def_ranges
                        .entry((doc.relative_path.clone(), occ.symbol.clone()))
                        .or_insert(range);
                    def_extents
                        .entry((doc.relative_path.clone(), occ.symbol.clone()))
                        .or_insert(occ.enclosing_range.unwrap_or(range));
                }
            }
        }
    }

    for doc in &index.documents {
        let file_id = id::file_id(&doc.relative_path);
        let mut file_node =
            Node::new(&file_id, NodeKind::File, &doc.relative_path).with_file(&doc.relative_path);
        if let Some(lang) = file_language.get(&doc.relative_path) {
            file_node = file_node.with_language(*lang);
        }
        let _ = graph.add_node(file_node);

        for sym in &doc.symbols {
            if sym.symbol.is_empty() {
                continue;
            }
            let kind = scip_kind(sym.kind);
            let qualified = if sym.symbol.is_empty() {
                sym.display_name.clone()
            } else {
                sym.symbol.clone()
            };
            let name = if sym.display_name.is_empty() {
                sym.symbol
                    .rsplit(' ')
                    .next()
                    .unwrap_or(&sym.symbol)
                    .to_string()
            } else {
                sym.display_name.clone()
            };
            let key = (kind, doc.relative_path.clone(), qualified.clone());
            let ordinal = ordinals.entry(key).or_insert(0);
            let node_id = id::symbol_id(kind, &doc.relative_path, &qualified, *ordinal);
            *ordinal += 1;

            let mut node = Node::new(&node_id, kind, name)
                .with_file(&doc.relative_path)
                .with_parent(&file_id)
                .with_qualified_name(&sym.symbol);
            if let Some(range) = def_ranges.get(&(doc.relative_path.clone(), sym.symbol.clone())) {
                node = node.with_range(range.into_source_range(doc.position_encoding));
            }
            if let Some(lang) = file_language.get(&doc.relative_path) {
                node = node.with_language(*lang);
            }
            let mut metadata = std::collections::BTreeMap::new();
            metadata.insert("scip_kind".to_string(), sym.kind.to_string());
            if !sym.documentation.is_empty() {
                metadata.insert("documentation".to_string(), sym.documentation.join("\n"));
            }
            node.metadata = metadata;
            if let Some(parent_sym) = &sym.enclosing_symbol {
                let pkey = global_key(&doc.relative_path, parent_sym);
                if let Some(pid) = symbol_node.get(&pkey) {
                    node = node.with_parent(pid.clone());
                }
            }
            if graph.add_node(node).unwrap_or(false) {
                doc_symbol_node.insert(
                    (doc.relative_path.clone(), sym.symbol.clone()),
                    node_id.clone(),
                );
                let gkey = global_key(&doc.relative_path, &sym.symbol);
                symbol_node.entry(gkey.clone()).or_insert(node_id.clone());
                defined_symbols.insert(gkey);
            }
            let _ = graph.add_edge(Edge::new(
                &file_id,
                &node_id,
                EdgeKind::Contains,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Compiler,
            ));
        }
    }

    // Second pass: occurrences → reference edges.
    let def_extents_by_doc: BTreeMap<String, Vec<(String, ScipRange)>> = {
        let mut m: BTreeMap<String, Vec<(String, ScipRange)>> = BTreeMap::new();
        for ((path, sym), range) in &def_extents {
            m.entry(path.clone())
                .or_default()
                .push((sym.clone(), *range));
        }
        m
    };

    for doc in &index.documents {
        let file_id = id::file_id(&doc.relative_path);
        let defs = def_extents_by_doc
            .get(&doc.relative_path)
            .cloned()
            .unwrap_or_default();
        for occ in &doc.occurrences {
            if occ.symbol.is_empty() {
                continue;
            }
            if occ.is_definition() {
                continue;
            }
            // Nearest enclosing definition supplies the edge source.
            let mut source = file_id.clone();
            if let (Some(occ_range), Some(enc)) = (occ.range, occ.enclosing_range) {
                let point = enc;
                let mut best: Option<(usize, String)> = None;
                for (sym, def_range) in &defs {
                    if def_range.contains(&point) || def_range.contains(&occ_range) {
                        let nid = doc_symbol_node
                            .get(&(doc.relative_path.clone(), sym.clone()))
                            .or_else(|| symbol_node.get(&global_key(&doc.relative_path, sym)))
                            .cloned();
                        if let Some(nid) = nid {
                            let span = def_range.span();
                            if best.as_ref().is_none_or(|(s, _)| span < *s) {
                                best = Some((span, nid));
                            }
                        }
                    }
                }
                if let Some((_, nid)) = best {
                    source = nid;
                }
            }

            let gkey = global_key(&doc.relative_path, &occ.symbol);
            let target =
                ensure_symbol_node(&mut graph, &mut symbol_node, index, doc, &occ.symbol, &gkey);
            let status = if defined_symbols.contains(&gkey) {
                ResolutionStatus::ResolvedInternal
            } else {
                ResolutionStatus::ResolvedExternal
            };
            let kind = if occ.roles & 0x2 != 0 {
                EdgeKind::Imports
            } else {
                EdgeKind::References
            };
            let site = occ
                .range
                .map(|r| r.into_source_range(doc.position_encoding));
            let mut edge = Edge::new(source, target, kind, status, ResolutionOrigin::Compiler);
            if let Some(site) = site {
                edge = edge.at(site);
            }
            let _ = graph.add_edge(edge);
        }
    }

    // SymbolInformation relationships (implements / type definition / etc.).
    for doc in &index.documents {
        for sym in &doc.symbols {
            let src_key = global_key(&doc.relative_path, &sym.symbol);
            let Some(src) = symbol_node.get(&src_key).cloned() else {
                continue;
            };
            for rel in &sym.relationships {
                if rel.symbol.is_empty() {
                    continue;
                }
                let rel_key = global_key(&doc.relative_path, &rel.symbol);
                let target = ensure_symbol_node(
                    &mut graph,
                    &mut symbol_node,
                    index,
                    doc,
                    &rel.symbol,
                    &rel_key,
                );
                let status = if defined_symbols.contains(&rel_key) {
                    ResolutionStatus::ResolvedInternal
                } else {
                    ResolutionStatus::ResolvedExternal
                };
                let kind = if rel.is_implementation {
                    EdgeKind::Implements
                } else if rel.is_type_definition {
                    EdgeKind::UsesType
                } else if rel.is_definition {
                    EdgeKind::Defines
                } else if rel.is_reference {
                    EdgeKind::References
                } else {
                    continue;
                };
                let _ = graph.add_edge(Edge::new(
                    src.clone(),
                    target,
                    kind,
                    status,
                    ResolutionOrigin::Compiler,
                ));
            }
        }
    }

    graph
}

#[allow(clippy::too_many_arguments)]
fn ensure_symbol_node(
    graph: &mut Graph,
    symbol_node: &mut BTreeMap<String, String>,
    index: &ScipIndex,
    doc: &ScipDocument,
    symbol: &str,
    gkey: &str,
) -> String {
    if let Some(id) = symbol_node.get(gkey) {
        return id.clone();
    }
    // Known only as a reference: external symbol node.
    let lang_tag = file_language_fallback(index, doc);
    let node_id = format!("external:{lang_tag}:{symbol}");
    if graph.node(&node_id).is_none() {
        let name = symbol.rsplit(' ').next().unwrap_or(symbol).to_string();
        let mut node =
            Node::new(&node_id, NodeKind::ExternalSymbol, name).with_qualified_name(symbol);
        if let Some(l) = language_for(&doc.language) {
            node = node.with_language(l);
        }
        node.metadata
            .insert("origin".to_string(), "scip".to_string());
        let _ = graph.add_node(node);
    }
    symbol_node.insert(gkey.to_string(), node_id.clone());
    node_id
}

fn file_language_fallback(index: &ScipIndex, doc: &ScipDocument) -> String {
    if !doc.language.is_empty() {
        return doc.language.clone();
    }
    index
        .documents
        .iter()
        .find(|d| !d.language.is_empty())
        .map(|d| d.language.clone())
        .unwrap_or_else(|| "scip".to_string())
}

/// Convenience: parse bytes and build the graph in one step.
pub fn graph_from_scip_bytes(bytes: &[u8]) -> Result<Graph, String> {
    Ok(graph_from_scip(&parse_scip(bytes)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Minimal protobuf encoder for tests.
    fn varint(mut n: u64) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let b = (n & 0x7f) as u8;
            n >>= 7;
            if n == 0 {
                out.push(b);
                return out;
            }
            out.push(b | 0x80);
        }
    }
    fn key(field: u32, wire: u32) -> Vec<u8> {
        varint(((field << 3) | wire) as u64)
    }
    fn s(field: u32, text: &str) -> Vec<u8> {
        let mut v = key(field, 2);
        v.extend(varint(text.len() as u64));
        v.extend(text.as_bytes());
        v
    }
    fn v(field: u32, n: u64) -> Vec<u8> {
        let mut v = key(field, 0);
        v.extend(varint(n));
        v
    }
    fn msg(field: u32, payload: &[u8]) -> Vec<u8> {
        let mut v = key(field, 2);
        v.extend(varint(payload.len() as u64));
        v.extend(payload);
        v
    }
    fn slr(line: u64, sc: u64, ec: u64) -> Vec<u8> {
        [v(1, line), v(2, sc), v(3, ec)].concat()
    }
    fn mlr(sl: u64, sc: u64, el: u64, ec: u64) -> Vec<u8> {
        [v(1, sl), v(2, sc), v(3, el), v(4, ec)].concat()
    }

    const M: &str = "rust cargo mycrate 0.1.0 mycrate/";

    fn symbol(name: &str, kind: u64, display: &str) -> Vec<u8> {
        [s(1, &format!("{M}{name}")), v(5, kind), s(6, display)].concat()
    }

    fn test_index() -> Vec<u8> {
        let main_def = [
            s(2, &format!("{M}main().")),
            v(3, 1),
            msg(8, &slr(5, 4, 8)),
            msg(11, &mlr(5, 0, 9, 1)),
        ]
        .concat();
        let helper_def = [
            s(2, &format!("{M}helper().")),
            v(3, 1),
            msg(8, &slr(3, 4, 10)),
            msg(10, &slr(3, 0, 4)),
        ]
        .concat();
        let helper_ref = [
            s(2, &format!("{M}helper().")),
            v(3, 0),
            msg(8, &slr(5, 8, 14)),
            msg(10, &slr(5, 4, 20)),
        ]
        .concat();
        let doc = [
            s(1, "src/main.rs"),
            s(4, "rust"),
            msg(2, &helper_def),
            msg(2, &main_def),
            msg(2, &helper_ref),
            msg(3, &symbol("helper().", 17, "helper")),
            msg(3, &symbol("main().", 17, "main")),
            v(6, 1),
        ]
        .concat();
        let meta = [s(3, "/tmp/mycrate"), msg(2, &s(1, "rust-analyzer"))].concat();
        [msg(1, &meta), msg(2, &doc)].concat()
    }

    #[test]
    fn parses_documents_symbols_and_occurrences() {
        let index = parse_scip(&test_index()).unwrap();
        assert_eq!(index.project_root, "/tmp/mycrate");
        assert_eq!(index.documents.len(), 1);
        let doc = &index.documents[0];
        assert_eq!(doc.relative_path, "src/main.rs");
        assert_eq!(doc.symbols.len(), 2);
        assert_eq!(doc.occurrences.len(), 3);
        assert!(doc.occurrences[0].is_definition());
        assert!(!doc.occurrences[2].is_definition());
    }

    #[test]
    fn builds_graph_with_enclosing_symbol_edges() {
        let index = parse_scip(&test_index()).unwrap();
        let graph = graph_from_scip(&index);

        let file = graph.node("file:src/main.rs").expect("file node");
        assert_eq!(file.kind, NodeKind::File);

        let main_id = format!("function:src/main.rs::{M}main().");
        let helper_id = format!("function:src/main.rs::{M}helper().");
        assert!(graph.node(&main_id).is_some());
        assert!(graph.node(&helper_id).is_some());

        // The reference occurrence inside main's body becomes a
        // main -> helper `references` edge attributed to main, not the file.
        let refs: Vec<_> = graph
            .edges()
            .iter()
            .filter(|e| e.kind == EdgeKind::References && e.target == helper_id)
            .collect();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].source, main_id);
        assert_eq!(refs[0].status, ResolutionStatus::ResolvedInternal);
        assert_eq!(refs[0].origin, ResolutionOrigin::Compiler);
        assert_eq!(refs[0].sites.len(), 1);
        assert_eq!(refs[0].sites[0].start.line, 6);
    }

    #[test]
    fn unknown_references_become_external_symbols() {
        let mut occ = s(2, &format!("{M}missing()."));
        occ.extend(v(3, 0));
        occ.extend(msg(8, &slr(5, 8, 14)));
        let doc = [
            s(1, "src/main.rs"),
            s(4, "rust"),
            msg(2, &occ),
            msg(3, &symbol("main().", 17, "main")),
        ]
        .concat();
        let index_bytes = [msg(2, &doc)].concat();
        let graph = graph_from_scip_bytes(&index_bytes).unwrap();
        let external = graph
            .nodes()
            .iter()
            .find(|n| n.kind == NodeKind::ExternalSymbol)
            .expect("external symbol node");
        assert!(external.id.starts_with("external:rust:"));
        assert!(graph.edges().iter().any(|e| e.target == external.id));
    }

    #[test]
    fn rejects_non_scip_input() {
        assert!(parse_scip(b"not a scip index").is_err());
    }
}
