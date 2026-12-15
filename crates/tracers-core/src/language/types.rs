use serde::{Deserialize, Serialize};

/// Languages recognised by Tracers.
///
/// JavaScript and JSX are companions of TypeScript rather than additional
/// primary languages, but they are represented as distinct languages so that
/// parser selection and reporting stay unambiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[serde(rename = "typescript")]
    TypeScript,
    #[serde(rename = "tsx")]
    Tsx,
    #[serde(rename = "javascript")]
    JavaScript,
    #[serde(rename = "jsx")]
    Jsx,
    #[serde(rename = "python")]
    Python,
    #[serde(rename = "go")]
    Go,
    #[serde(rename = "rust")]
    Rust,
    #[serde(rename = "kotlin")]
    Kotlin,
    #[serde(rename = "swift")]
    Swift,
    #[serde(rename = "java")]
    Java,
    #[serde(rename = "csharp")]
    CSharp,
    #[serde(rename = "php")]
    Php,
    #[serde(rename = "ruby")]
    Ruby,
    #[serde(rename = "c")]
    C,
    #[serde(rename = "cpp")]
    Cpp,
    #[serde(rename = "dart")]
    Dart,
    #[serde(rename = "scala")]
    Scala,
    #[serde(rename = "r")]
    R,
    #[serde(rename = "zig")]
    Zig,
    #[serde(rename = "matlab")]
    Matlab,
    #[serde(rename = "gdscript")]
    GdScript,
    #[serde(rename = "bash")]
    Bash,
    #[serde(rename = "markdown")]
    Markdown,
    #[serde(rename = "lua")]
    Lua,
    #[serde(rename = "haskell")]
    Haskell,
    #[serde(rename = "ocaml")]
    Ocaml,
    #[serde(rename = "elixir")]
    Elixir,
    #[serde(rename = "julia")]
    Julia,
    #[serde(rename = "powershell")]
    Powershell,
    #[serde(rename = "fsharp")]
    FSharp,
    #[serde(rename = "erlang")]
    Erlang,
    #[serde(rename = "pascal")]
    Pascal,
    #[serde(rename = "fortran")]
    Fortran,
    #[serde(rename = "common_lisp")]
    CommonLisp,
    #[serde(rename = "solidity")]
    Solidity,
    #[serde(rename = "vbnet")]
    VbNet,
    #[serde(rename = "nix")]
    Nix,
    #[serde(rename = "prisma")]
    Prisma,
    #[serde(rename = "graphql")]
    Graphql,
    #[serde(rename = "proto")]
    Proto,
    #[serde(rename = "razor")]
    Razor,
    /// SQL — hand-parsed schema ingest (`tracers docs`), no tree-sitter
    /// grammar. Not part of `scan` discovery.
    #[serde(rename = "sql")]
    Sql,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguageFamily {
    /// Languages without a dedicated family bucket yet.
    Other,
    EcmaScript,
    Python,
    Go,
    Rust,
    Kotlin,
    Swift,
    Java,
    CSharp,
    Php,
    Ruby,
    C,
    Cpp,
    Dart,
    Scala,
    R,
    Zig,
    Matlab,
    GdScript,
    Bash,
    Markdown,
}
