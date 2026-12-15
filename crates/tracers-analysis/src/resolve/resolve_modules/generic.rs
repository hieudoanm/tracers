//! Module resolution for `ImportKind::Generic` — the heuristic imports
//! emitted by the generic tree-sitter adapter.
//!
//! Specifiers arrive as written (`"./util"`, `"foo/bar"`, `"Data.Map"`,
//! `"Foo.Bar"`). Candidates are probed against the repository file index:
//! exact paths, extension completion, `init`/`mod`/`__init__` module files,
//! and dotted-name → path conversion. Exactly one match resolves to
//! `ModuleRef::File`; zero or several fall back to `ModuleRef::External`
//! so the edge stays explicit rather than guessed.

use std::collections::BTreeSet;

use tracers_parser::ImportData;

use crate::index::ModuleRef;

use super::super::resolve_import_pass::ImportContext;
use super::super::resolve_types::Resolution;

/// Extensions the generic tier covers; used to complete extensionless
/// specifiers (`foo/bar` → `foo/bar.lua`).
const EXTS: &[&str] = &[
    "lua", "ex", "exs", "hrl", "erl", "sol", "proto", "gql", "graphql", "nix", "fs", "fsi", "fsx",
    "ml", "mli", "hs", "lhs", "jl", "pas", "pp", "dpr", "dpk", "lpr", "f", "f90", "f95", "f03",
    "f08", "for", "ftn", "lisp", "cl", "lsp", "el", "vb", "ps1", "psm1", "psd1", "prisma", "razor",
    "cshtml", "vbhtml", "zig", "gd", "sh", "bash", "r", "rmd", "m", "scala", "sc", "dart", "kt",
    "kts", "swift", "java", "cs", "php", "rb", "c", "h", "cpp", "cc", "cxx", "hpp", "hh", "hxx",
    "rs", "go", "py", "pyi", "ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs",
];

const INIT_NAMES: &[&str] = &["init", "mod", "__init__", "index"];

pub(crate) fn resolve_generic(
    ctx: &ImportContext<'_>,
    import: &ImportData,
) -> std::result::Result<ModuleRef, Resolution> {
    let raw = import.module.trim().trim_matches(|c| c == '"' || c == '\'');
    if raw.is_empty() {
        return Err(Resolution::Unresolved {
            name: import.module.clone(),
        });
    }
    let norm = normalize_specifier(ctx, raw);
    let mut candidates: Vec<String> = vec![norm.clone()];
    for ext in EXTS {
        candidates.push(format!("{norm}.{ext}"));
    }
    for init in INIT_NAMES {
        for ext in EXTS {
            candidates.push(format!("{norm}/{init}.{ext}"));
        }
    }
    // Dotted modules (`Data.Map`, `Foo.Bar`) also map to paths.
    if norm.contains('.') && !norm.contains('/') {
        let slashed = norm.replace('.', "/");
        candidates.push(slashed.clone());
        for ext in EXTS {
            candidates.push(format!("{slashed}.{ext}"));
        }
        let lower = slashed.to_ascii_lowercase();
        if lower != slashed {
            candidates.push(lower.clone());
            for ext in EXTS {
                candidates.push(format!("{lower}.{ext}"));
            }
        }
    }

    let hits: BTreeSet<String> = candidates
        .into_iter()
        .filter(|c| ctx.index.files.contains_key(c))
        .collect();
    match hits.len() {
        1 => Ok(ModuleRef::File(hits.into_iter().next().unwrap())),
        _ => Ok(ModuleRef::External(raw.to_string())),
    }
}

/// Normalize a specifier against the importing file's directory:
/// strips `./`, resolves `../` segments, keeps everything else.
fn normalize_specifier(ctx: &ImportContext<'_>, raw: &str) -> String {
    let mut base: Vec<&str> = if raw.starts_with("..") || raw.starts_with("./") || raw.contains('/')
    {
        ctx.path
            .rsplit_once('/')
            .map(|(dir, _)| dir)
            .unwrap_or("")
            .split('/')
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        Vec::new()
    };
    let mut out: Vec<String> = Vec::new();
    for seg in raw.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if out.pop().is_none() {
                    base.pop();
                }
            }
            s => out.push(s.to_string()),
        }
    }
    let mut parts: Vec<String> = base.iter().map(|s| s.to_string()).collect();
    parts.extend(out);
    parts.join("/")
}
