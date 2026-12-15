//! SQL schema ingest: `.sql` files (pg_dump / migration style) become
//! graph nodes — `CREATE TABLE` → `struct` nodes, columns → `property`
//! nodes, `CREATE TYPE ... AS ENUM` → `enum` nodes. `FOREIGN KEY ...
//! REFERENCES` emits `references` edges between tables; column types that
//! name another table in the same scan emit `uses_type` edges. Everything
//! is line-based and deterministic — no SQL parser dependency.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tracers_core::edge::{Edge, EdgeKind, ResolutionOrigin, ResolutionStatus};
use tracers_core::graph::Graph;
use tracers_core::language::Language;
use tracers_core::node::{Node, NodeKind};

use super::docs::IGNORED_DIRS as DOC_IGNORED;

struct SqlFile {
    rel: String,
    abs: PathBuf,
}

fn collect_sql(root: &Path) -> Vec<SqlFile> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                if !name.starts_with('.') && !DOC_IGNORED.contains(&name.as_ref()) {
                    stack.push(path);
                }
                continue;
            }
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
            {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                files.push(SqlFile { rel, abs: path });
            }
        }
    }
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    files
}

struct Column {
    name: String,
    type_name: String,
}

struct TableDef {
    name: String,
    columns: Vec<Column>,
    /// (column_name, referenced_table)
    foreign_keys: Vec<(String, String)>,
}

/// Strip SQL comments (`--` line, `/* */` block) so keywords inside
/// comments don't parse as statements.
fn strip_comments(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len());
    let mut chars = sql.chars().peekable();
    let mut in_block = false;
    let mut in_line = false;
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_line {
            if c == '\n' {
                in_line = false;
                out.push(c);
            }
            continue;
        }
        if in_block {
            if c == '*' && chars.peek() == Some(&'/') {
                chars.next();
                in_block = false;
            }
            continue;
        }
        if in_string {
            out.push(c);
            if c == '\'' {
                in_string = false;
            }
            continue;
        }
        match c {
            '-' if chars.peek() == Some(&'-') => {
                chars.next();
                in_line = true;
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                in_block = true;
            }
            '\'' => {
                in_string = true;
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn split_statements(sql: &str) -> Vec<String> {
    // Split on `;` at top level (outside strings/parens we don't need to
    // be perfect — CREATE TABLE bodies rarely nest semicolons).
    let mut stmts = Vec::new();
    let mut cur = String::new();
    let mut in_string = false;
    for c in sql.chars() {
        match c {
            '\'' => {
                in_string = !in_string;
                cur.push(c);
            }
            ';' if !in_string => {
                let s = cur.trim();
                if !s.is_empty() {
                    stmts.push(s.to_string());
                }
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    let s = cur.trim();
    if !s.is_empty() {
        stmts.push(s.to_string());
    }
    stmts
}

/// Parse `CREATE TABLE [IF NOT EXISTS] [schema.]name ( ... )` into a
/// TableDef. Returns None for non-table statements.
fn parse_create_table(stmt: &str) -> Option<TableDef> {
    // Token-level keyword match (case-insensitive); names keep original
    // case.
    let norm_toks: Vec<String> = stmt
        .split_whitespace()
        .map(|t| {
            t.trim_end_matches(|c: char| !c.is_ascii_alphabetic())
                .to_ascii_uppercase()
        })
        .collect();
    let mut i = 0usize;
    if norm_toks.first().map(String::as_str) != Some("CREATE") {
        return None;
    }
    i += 1;
    if norm_toks.get(i).map(String::as_str) == Some("OR") {
        i += 3; // OR REPLACE TABLE
    }
    if norm_toks.get(i).map(String::as_str) != Some("TABLE") {
        return None;
    }
    i += 1;
    if norm_toks
        .get(i..i + 3)
        .is_some_and(|w| w[0] == "IF" && w[1] == "NOT" && w[2] == "EXISTS")
    {
        i += 3;
    }
    let orig_toks: Vec<&str> = stmt.split_whitespace().collect();
    let name_tok = orig_toks.get(i)?;
    let name_part = name_tok
        .trim_end_matches('(')
        .trim_end_matches(',')
        .trim_end_matches(';');
    let name = name_part
        .split('.')
        .next_back()
        .unwrap_or(name_part)
        .trim()
        .trim_matches('"')
        .trim_matches('`')
        .to_string();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    // Body starts at the first `(` in the original statement.
    let paren_idx = stmt.find('(')?;
    let body = &stmt[paren_idx + 1..];
    // Find matching close paren.
    let mut depth = 1usize;
    let mut end = 0usize;
    for (i, c) in body.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end = i;
                    break;
                }
            }
            _ => {}
        }
    }
    let inner = &body[..end];

    let mut columns = Vec::new();
    let mut foreign_keys = Vec::new();
    // Split column defs on top-level commas.
    let mut depth = 0usize;
    let mut cur = String::new();
    let mut defs: Vec<String> = Vec::new();
    for c in inner.chars() {
        match c {
            '(' => {
                depth += 1;
                cur.push(c);
            }
            ')' => {
                depth -= 1;
                cur.push(c);
            }
            ',' if depth == 0 => {
                defs.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        defs.push(cur.trim().to_string());
    }

    for def in defs {
        let def_trim = def.trim();
        let def_upper = def_trim.to_ascii_uppercase();
        if def_upper.starts_with("CONSTRAINT")
            || def_upper.starts_with("PRIMARY")
            || def_upper.starts_with("UNIQUE")
            || def_upper.starts_with("CHECK")
            || def_upper.starts_with("KEY")
            || def_upper.starts_with("INDEX")
        {
            // FOREIGN KEY may appear bare or after CONSTRAINT name.
            if def_upper.contains("FOREIGN KEY") && def_upper.contains("REFERENCES") {
                let rt = &def_trim[def_upper.find("REFERENCES").unwrap() + "REFERENCES".len()..];
                let rt = rt.trim_start();
                let rt = rt
                    .split(['(', ' ', '\n'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .split('.')
                    .next_back()
                    .unwrap_or("")
                    .trim_matches('"')
                    .to_string();
                if !rt.is_empty() {
                    // Column name lives inside `FOREIGN KEY (col, ...)`;
                    // `CONSTRAINT name` prefixes it otherwise.
                    let col = def_trim
                        .split("FOREIGN KEY")
                        .nth(1)
                        .and_then(|rest| rest.split('(').nth(1))
                        .and_then(|inner| inner.split([')', ',']).next())
                        .map(str::trim)
                        .filter(|c| !c.is_empty())
                        .map(str::to_string)
                        .or_else(|| {
                            def_trim
                                .split_whitespace()
                                .nth(1)
                                .map(|c| c.trim_matches(|ch| ch == '(' || ch == ')').to_string())
                        })
                        .unwrap_or_default()
                        .trim_matches('"')
                        .trim_matches('`')
                        .to_string();
                    if !col.is_empty() {
                        foreign_keys.push((col, rt));
                    }
                }
            }
            continue;
        }
        // Inline `col TYPE REFERENCES reftable` — capture FK too.
        let mut parts = def_trim.split_whitespace();
        let col = parts
            .next()
            .unwrap_or("")
            .trim_matches('"')
            .trim_matches('`');
        if col.is_empty() {
            continue;
        }
        let type_name = parts.next().unwrap_or("").trim_matches('"').to_string();
        if !type_name.is_empty() {
            columns.push(Column {
                name: col.to_string(),
                type_name,
            });
        }
        let def_up = def_trim.to_ascii_uppercase();
        if let Some(off) = def_up.find("REFERENCES") {
            let rt = &def_trim[off + "REFERENCES".len()..];
            let rt = rt.trim_start();
            let rt = rt
                .split(['(', ' ', '\n'])
                .next()
                .unwrap_or("")
                .trim()
                .split('.')
                .next_back()
                .unwrap_or("")
                .trim_matches('"')
                .to_string();
            if !rt.is_empty() {
                foreign_keys.push((col.to_string(), rt));
            }
        }
    }
    Some(TableDef {
        name,
        columns,
        foreign_keys,
    })
}

/// Parse `CREATE TYPE name AS ENUM (...)` → enum name.
fn parse_create_enum(stmt: &str) -> Option<String> {
    let upper = stmt.to_ascii_uppercase();
    if !upper.starts_with("CREATE TYPE") || !upper.contains("AS ENUM") {
        return None;
    }
    // Name = first token after CREATE [TYPE] [IF NOT EXISTS], original case.
    let toks: Vec<&str> = stmt.split_whitespace().collect();
    let mut i = 2usize; // skip CREATE TYPE
    if toks.get(i..i + 3).is_some_and(|w| {
        w[0].eq_ignore_ascii_case("IF")
            && w[1].eq_ignore_ascii_case("NOT")
            && w[2].eq_ignore_ascii_case("EXISTS")
    }) {
        i += 3;
    }
    let name = toks
        .get(i)?
        .trim_end_matches('(')
        .split('.')
        .next_back()?
        .trim_matches('"')
        .to_string();
    if name.is_empty() {
        return None;
    }
    Some(name)
}

/// Scan `root` for `.sql` files and add schema nodes/edges to `graph`.
/// Returns (tables, enums) counts for reporting.
pub fn add_sql_schema(graph: &mut Graph, root: &Path) -> (usize, usize) {
    let files = collect_sql(root);
    if files.is_empty() {
        return (0, 0);
    }

    // First pass: parse every statement; node ids are precomputed below.
    let mut parsed: Vec<(String, Vec<TableDef>, Vec<String>)> = Vec::new();
    for f in &files {
        let sql = std::fs::read_to_string(&f.abs).unwrap_or_default();
        let sql = strip_comments(&sql);
        let mut tables = Vec::new();
        let mut enums = Vec::new();
        for stmt in split_statements(&sql) {
            if let Some(t) = parse_create_table(&stmt) {
                tables.push(t);
            } else if let Some(e) = parse_create_enum(&stmt) {
                enums.push(e);
            }
        }
        parsed.push((f.rel.clone(), tables, enums));
    }

    // Precompute name → node ids so FKs/type refs resolve regardless of
    // file order. Ambiguous names (same table in several files) stay
    // unlinked rather than guessed.
    let mut ids_by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (rel, tables, enums) in &parsed {
        for table in tables {
            ids_by_name
                .entry(table.name.clone())
                .or_default()
                .push(format!("table:{rel}::{}", table.name));
        }
        for enum_name in enums {
            ids_by_name
                .entry(enum_name.clone())
                .or_default()
                .push(format!("enum_type:{rel}::{enum_name}"));
        }
    }
    let unique_target = |name: &str| -> Option<String> {
        ids_by_name.get(name).and_then(|ids| {
            if ids.len() == 1 {
                ids.first().cloned()
            } else {
                None
            }
        })
    };

    let mut table_count = 0usize;
    let mut enum_count = 0usize;

    for (rel, tables, enums) in &parsed {
        let file_id = format!("file:{rel}");
        let _ = graph.add_node(
            Node::new(
                &file_id,
                NodeKind::File,
                rel.rsplit('/').next().unwrap_or(rel),
            )
            .with_file(rel)
            .with_language(Language::Sql),
        );
        for table in tables {
            let node_id = format!("table:{rel}::{}", table.name);
            table_count += 1;
            let mut node = Node::new(&node_id, NodeKind::Struct, &table.name)
                .with_file(rel)
                .with_language(Language::Sql)
                .with_qualified_name(&table.name);
            node.metadata.insert("sql".to_string(), "table".to_string());
            let _ = graph.add_node(node);
            let _ = graph.add_edge(Edge::new(
                &file_id,
                &node_id,
                EdgeKind::Contains,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Syntax,
            ));
            for col in &table.columns {
                let col_id = format!("column:{rel}::{}.{}", table.name, col.name);
                let mut cnode = Node::new(&col_id, NodeKind::Property, &col.name)
                    .with_file(rel)
                    .with_language(Language::Sql);
                cnode
                    .metadata
                    .insert("sql_type".to_string(), col.type_name.clone());
                let _ = graph.add_node(cnode);
                let _ = graph.add_edge(Edge::new(
                    &node_id,
                    &col_id,
                    EdgeKind::Contains,
                    ResolutionStatus::ResolvedInternal,
                    ResolutionOrigin::Syntax,
                ));
                // Column type naming another table/enum → uses_type edge.
                let type_base = col
                    .type_name
                    .split(['(', ' '])
                    .next()
                    .unwrap_or("")
                    .trim_matches('"')
                    .to_string();
                if let Some(target) = unique_target(&type_base) {
                    let _ = graph.add_edge(Edge::new(
                        &col_id,
                        &target,
                        EdgeKind::UsesType,
                        ResolutionStatus::ResolvedInternal,
                        ResolutionOrigin::Syntax,
                    ));
                }
            }
            for (col_name, reftable) in &table.foreign_keys {
                let col_id = format!("column:{rel}::{}.{}", table.name, col_name);
                if let Some(target) = unique_target(reftable) {
                    let _ = graph.add_edge(Edge::new(
                        &col_id,
                        &target,
                        EdgeKind::References,
                        ResolutionStatus::ResolvedInternal,
                        ResolutionOrigin::Syntax,
                    ));
                }
            }
        }
        for enum_name in enums {
            enum_count += 1;
            let node_id = format!("enum_type:{rel}::{enum_name}");
            let mut node = Node::new(&node_id, NodeKind::Enum, enum_name)
                .with_file(rel)
                .with_language(Language::Sql)
                .with_qualified_name(enum_name);
            node.metadata.insert("sql".to_string(), "enum".to_string());
            let _ = graph.add_node(node);
            let _ = graph.add_edge(Edge::new(
                &file_id,
                &node_id,
                EdgeKind::Contains,
                ResolutionStatus::ResolvedInternal,
                ResolutionOrigin::Syntax,
            ));
        }
    }
    (table_count, enum_count)
}
