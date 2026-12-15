mod bash;
mod c;
mod cpp;
mod csharp;
mod dart;
mod gdscript;
pub(crate) mod generic;
mod go;
mod java;
mod kotlin;
pub(crate) mod markdown;
mod matlab;
mod php;
mod python;
mod r;
mod ruby;
mod rust;
mod scala;
mod swift;
mod typescript;
mod zig;

use tree_sitter::Tree;

use tracers_core::Language;

use crate::syntax::ParsedFile;

pub fn parse(language: Language, path: &str, source: &str, tree: &Tree) -> ParsedFile {
    match language {
        Language::TypeScript | Language::Tsx | Language::JavaScript | Language::Jsx => {
            typescript::parse(language, path, source, tree)
        }
        Language::Python => python::parse(language, path, source, tree),
        Language::Go => go::parse(language, path, source, tree),
        Language::Rust => rust::parse(language, path, source, tree),
        Language::Kotlin => kotlin::parse(language, path, source, tree),
        Language::Swift => swift::parse(language, path, source, tree),
        Language::Java => java::parse(language, path, source, tree),
        Language::CSharp => csharp::parse(language, path, source, tree),
        Language::Php => php::parse(language, path, source, tree),
        Language::Ruby => ruby::parse(language, path, source, tree),
        Language::C => c::parse(language, path, source, tree),
        Language::Cpp => cpp::parse(language, path, source, tree),
        Language::Dart => dart::parse(language, path, source, tree),
        Language::Scala => scala::parse(language, path, source, tree),
        Language::R => r::parse(language, path, source, tree),
        Language::Markdown => markdown::parse(language, path, source, tree),
        Language::Zig => zig::parse(language, path, source, tree),
        Language::Matlab => matlab::parse(language, path, source, tree),
        Language::GdScript => gdscript::parse(language, path, source, tree),
        Language::Bash => bash::parse(language, path, source, tree),
        Language::Lua
        | Language::Haskell
        | Language::Ocaml
        | Language::Elixir
        | Language::Julia
        | Language::Powershell
        | Language::FSharp
        | Language::Erlang
        | Language::Pascal
        | Language::Fortran
        | Language::CommonLisp
        | Language::Solidity
        | Language::VbNet
        | Language::Nix
        | Language::Prisma
        | Language::Graphql
        | Language::Proto
        | Language::Razor => generic::parse(language, path, source, tree),
        // SQL has no tree-sitter grammar — it is hand-parsed by
        // `tracers-analysis::sql` during `tracers docs` ingest. This arm
        // is unreachable through normal discovery (`.sql` maps to no
        // parser language); return an empty file defensively.
        Language::Sql => ParsedFile {
            path: path.to_string(),
            language,
            source_hash: String::new(),
            module_name: None,
            symbols: Vec::new(),
            imports: Vec::new(),
            calls: Vec::new(),
            type_refs: Vec::new(),
            heritage: Vec::new(),
            locals: Vec::new(),
            diagnostics: Vec::new(),
            parse_error_count: 0,
        },
    }
}
