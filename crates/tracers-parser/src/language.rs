use tracers_core::Language;

extern crate tree_sitter_bash;
extern crate tree_sitter_c;
extern crate tree_sitter_c_sharp;
extern crate tree_sitter_commonlisp;
extern crate tree_sitter_cpp;
extern crate tree_sitter_dart;
extern crate tree_sitter_elixir;
extern crate tree_sitter_erlang;
extern crate tree_sitter_fortran;
extern crate tree_sitter_fsharp;
extern crate tree_sitter_gdscript;
extern crate tree_sitter_graphql;
extern crate tree_sitter_haskell;
extern crate tree_sitter_java;
extern crate tree_sitter_julia;
extern crate tree_sitter_lua;
extern crate tree_sitter_matlab;
extern crate tree_sitter_nix;
extern crate tree_sitter_ocaml;
extern crate tree_sitter_pascal;
extern crate tree_sitter_php;
extern crate tree_sitter_powershell;
extern crate tree_sitter_prisma;
extern crate tree_sitter_proto;
extern crate tree_sitter_r;
extern crate tree_sitter_razor;
extern crate tree_sitter_ruby;
extern crate tree_sitter_scala;
extern crate tree_sitter_solidity;
extern crate tree_sitter_vb_dotnet;
extern crate tree_sitter_zig;

/// Return the tree-sitter grammar for a Tracers language.
pub fn tree_sitter_language(language: Language) -> tree_sitter::Language {
    match language {
        Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Language::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
        Language::JavaScript | Language::Jsx => tree_sitter_javascript::LANGUAGE.into(),
        Language::Python => tree_sitter_python::LANGUAGE.into(),
        Language::Go => tree_sitter_go::LANGUAGE.into(),
        Language::Rust => tree_sitter_rust::LANGUAGE.into(),
        Language::Kotlin => tree_sitter_kt::LANGUAGE.into(),
        Language::Swift => tree_sitter_swift::LANGUAGE.into(),
        Language::Java => tree_sitter_java::LANGUAGE.into(),
        Language::CSharp => tree_sitter_c_sharp::LANGUAGE.into(),
        Language::Php => tree_sitter_php::LANGUAGE_PHP.into(),
        Language::Ruby => tree_sitter_ruby::LANGUAGE.into(),
        Language::C => tree_sitter_c::LANGUAGE.into(),
        Language::Cpp => tree_sitter_cpp::LANGUAGE.into(),
        Language::Dart => tree_sitter_dart::LANGUAGE.into(),
        Language::Scala => tree_sitter_scala::LANGUAGE.into(),
        Language::R => tree_sitter_r::LANGUAGE.into(),
        // Markdown is handled without a tree-sitter grammar: the adapter
        // scans wikilinks directly. Returning another language's grammar
        // here previously masked that invariant.
        Language::Markdown => {
            unreachable!("markdown parsing does not use a tree-sitter grammar")
        }
        Language::Zig => tree_sitter_zig::LANGUAGE.into(),
        Language::Matlab => tree_sitter_matlab::LANGUAGE.into(),
        Language::GdScript => tree_sitter_gdscript::LANGUAGE.into(),
        Language::Bash => tree_sitter_bash::LANGUAGE.into(),
        Language::Lua => tree_sitter_lua::LANGUAGE.into(),
        Language::Haskell => tree_sitter_haskell::LANGUAGE.into(),
        Language::Ocaml => tree_sitter_ocaml::LANGUAGE_OCAML.into(),
        Language::Elixir => tree_sitter_elixir::LANGUAGE.into(),
        Language::Julia => tree_sitter_julia::LANGUAGE.into(),
        Language::Powershell => tree_sitter_powershell::LANGUAGE.into(),
        Language::FSharp => tree_sitter_fsharp::LANGUAGE_FSHARP.into(),
        Language::Erlang => tree_sitter_erlang::LANGUAGE.into(),
        Language::Pascal => tree_sitter_pascal::LANGUAGE.into(),
        Language::Fortran => tree_sitter_fortran::LANGUAGE.into(),
        Language::CommonLisp => tree_sitter_commonlisp::LANGUAGE_COMMONLISP.into(),
        Language::Solidity => tree_sitter_solidity::LANGUAGE.into(),
        Language::VbNet => tree_sitter_vb_dotnet::LANGUAGE.into(),
        Language::Nix => tree_sitter_nix::LANGUAGE.into(),
        Language::Prisma => tree_sitter_prisma::LANGUAGE.into(),
        Language::Graphql => tree_sitter_graphql::LANGUAGE.into(),
        Language::Proto => tree_sitter_proto::LANGUAGE.into(),
        Language::Razor => tree_sitter_razor::LANGUAGE.into(),
        // SQL is hand-parsed by tracers-analysis (no grammar).
        Language::Sql => {
            unreachable!("sql parsing does not use a tree-sitter grammar")
        }
    }
}

/// Pinned grammar crate version. Included in the syntax cache key so grammar
/// upgrades invalidate cached syntax data.
pub fn grammar_version(language: Language) -> &'static str {
    match language {
        Language::TypeScript | Language::Tsx => "tree-sitter-typescript 0.23.2",
        Language::JavaScript | Language::Jsx => "tree-sitter-javascript 0.25.0",
        Language::Python => "tree-sitter-python 0.25.0",
        Language::Go => "tree-sitter-go 0.25.0",
        Language::Rust => "tree-sitter-rust 0.24.2",
        Language::Kotlin => "tree-sitter-kt 0.1.0",
        Language::Swift => "tree-sitter-swift 0.7.4",
        Language::Java => "tree-sitter-java 0.23.5",
        Language::CSharp => "tree-sitter-c-sharp 0.23.1",
        Language::Php => "tree-sitter-php 0.23.11",
        Language::Ruby => "tree-sitter-ruby 0.23.1",
        Language::C => "tree-sitter-c 0.23.6",
        Language::Cpp => "tree-sitter-cpp 0.23.4",
        Language::Dart => "tree-sitter-dart 0.0.4",
        Language::Scala => "tree-sitter-scala 0.24.0",
        Language::R => "tree-sitter-r 1.2.0",
        Language::Markdown => "n/a",
        Language::Zig => "tree-sitter-zig 1.1.2",
        Language::Matlab => "tree-sitter-matlab 1.3.1",
        Language::GdScript => "tree-sitter-gdscript 6.1.0",
        Language::Bash => "tree-sitter-bash 0.25.1",
        Language::Lua => "tree-sitter-lua 0.5.0",
        Language::Haskell => "tree-sitter-haskell 0.24.1",
        Language::Ocaml => "tree-sitter-ocaml 0.26.0",
        Language::Elixir => "tree-sitter-elixir 0.3.5",
        Language::Julia => "tree-sitter-julia 0.23.1",
        Language::Powershell => "tree-sitter-powershell 0.26.6",
        Language::FSharp => "tree-sitter-fsharp 0.3.13",
        Language::Erlang => "tree-sitter-erlang 0.23.0",
        Language::Pascal => "tree-sitter-pascal 0.10.2",
        Language::Fortran => "tree-sitter-fortran 0.6.0",
        Language::CommonLisp => "tree-sitter-commonlisp 0.4.1",
        Language::Solidity => "tree-sitter-solidity 1.2.13",
        Language::VbNet => "tree-sitter-vb-dotnet 0.1.0",
        Language::Nix => "tree-sitter-nix 0.3.0",
        Language::Prisma => "tree-sitter-prisma 0.2.2",
        Language::Graphql => "tree-sitter-graphql 0.3.0",
        Language::Proto => "tree-sitter-proto 0.6.1",
        Language::Razor => "tree-sitter-razor 0.1.0",
        Language::Sql => "n/a",
    }
}

pub fn parser_runtime_version() -> &'static str {
    "tree-sitter 0.27.1"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_builds_a_grammar() {
        for language in Language::ALL {
            // Markdown and SQL are parsed without a grammar.
            if matches!(language, Language::Markdown | Language::Sql) {
                continue;
            }
            let grammar = tree_sitter_language(language);
            assert!(grammar.node_kind_count() > 0, "{language}");
            assert!(!grammar_version(language).is_empty());
        }
    }
}
