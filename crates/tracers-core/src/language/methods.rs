use crate::language::types::{Language, LanguageFamily};

impl Language {
    pub const ALL: [Language; 41] = [
        Language::TypeScript,
        Language::Tsx,
        Language::JavaScript,
        Language::Jsx,
        Language::Python,
        Language::Go,
        Language::Rust,
        Language::Kotlin,
        Language::Swift,
        Language::Java,
        Language::CSharp,
        Language::Php,
        Language::Ruby,
        Language::C,
        Language::Cpp,
        Language::Dart,
        Language::Scala,
        Language::R,
        Language::Zig,
        Language::Matlab,
        Language::GdScript,
        Language::Bash,
        Language::Lua,
        Language::Haskell,
        Language::Ocaml,
        Language::Elixir,
        Language::Julia,
        Language::Powershell,
        Language::FSharp,
        Language::Erlang,
        Language::Pascal,
        Language::Fortran,
        Language::CommonLisp,
        Language::Solidity,
        Language::VbNet,
        Language::Nix,
        Language::Prisma,
        Language::Graphql,
        Language::Proto,
        Language::Razor,
        Language::Sql,
    ];

    /// Primary languages listed in the project specification.
    pub const PRIMARY: [Language; 15] = [
        Language::TypeScript,
        Language::Python,
        Language::Go,
        Language::Rust,
        Language::Kotlin,
        Language::Swift,
        Language::Java,
        Language::CSharp,
        Language::Php,
        Language::Ruby,
        Language::C,
        Language::Cpp,
        Language::Dart,
        Language::Scala,
        Language::R,
    ];

    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "ts" | "mts" | "cts" => Some(Language::TypeScript),
            "tsx" => Some(Language::Tsx),
            "js" | "mjs" | "cjs" => Some(Language::JavaScript),
            "jsx" => Some(Language::Jsx),
            "py" | "pyi" => Some(Language::Python),
            "go" => Some(Language::Go),
            "rs" => Some(Language::Rust),
            "kt" | "kts" => Some(Language::Kotlin),
            "swift" => Some(Language::Swift),
            "java" => Some(Language::Java),
            "cs" => Some(Language::CSharp),
            "php" => Some(Language::Php),
            "rb" => Some(Language::Ruby),
            "c" | "h" => Some(Language::C),
            "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => Some(Language::Cpp),
            "dart" => Some(Language::Dart),
            "scala" | "sc" => Some(Language::Scala),
            "r" | "rmd" => Some(Language::R),
            "zig" => Some(Language::Zig),
            "m" => Some(Language::Matlab),
            "gd" => Some(Language::GdScript),
            "sh" | "bash" => Some(Language::Bash),
            "md" | "markdown" => Some(Language::Markdown),
            "lua" => Some(Language::Lua),
            "hs" | "lhs" => Some(Language::Haskell),
            "ml" | "mli" => Some(Language::Ocaml),
            "ex" | "exs" => Some(Language::Elixir),
            "jl" => Some(Language::Julia),
            "ps1" | "psm1" | "psd1" => Some(Language::Powershell),
            "fs" | "fsx" | "fsi" => Some(Language::FSharp),
            "erl" | "hrl" => Some(Language::Erlang),
            "pp" | "pas" | "dpr" | "dpk" | "lpr" => Some(Language::Pascal),
            "f" | "f90" | "f95" | "f03" | "f08" | "for" | "ftn" => Some(Language::Fortran),
            "lisp" | "cl" | "lsp" | "el" => Some(Language::CommonLisp),
            "sol" => Some(Language::Solidity),
            "vb" => Some(Language::VbNet),
            "nix" => Some(Language::Nix),
            "prisma" => Some(Language::Prisma),
            "gql" | "graphql" => Some(Language::Graphql),
            "proto" => Some(Language::Proto),
            "cshtml" | "vbhtml" | "razor" => Some(Language::Razor),
            _ => None,
        }
    }

    /// Parse a user-provided language name.
    pub fn parse_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "typescript" | "ts" => Some(Language::TypeScript),
            "tsx" => Some(Language::Tsx),
            "javascript" | "js" => Some(Language::JavaScript),
            "jsx" => Some(Language::Jsx),
            "python" | "py" => Some(Language::Python),
            "go" | "golang" => Some(Language::Go),
            "rust" | "rs" => Some(Language::Rust),
            "kotlin" | "kt" => Some(Language::Kotlin),
            "swift" => Some(Language::Swift),
            "java" => Some(Language::Java),
            "csharp" | "c#" | "cs" => Some(Language::CSharp),
            "php" => Some(Language::Php),
            "ruby" | "rb" => Some(Language::Ruby),
            "c" => Some(Language::C),
            "cpp" | "c++" | "cxx" | "cc" => Some(Language::Cpp),
            "dart" => Some(Language::Dart),
            "scala" => Some(Language::Scala),
            "r" => Some(Language::R),
            "zig" => Some(Language::Zig),
            "matlab" | "m" => Some(Language::Matlab),
            "gdscript" | "gd" => Some(Language::GdScript),
            "bash" | "sh" => Some(Language::Bash),
            "markdown" | "md" => Some(Language::Markdown),
            "lua" => Some(Language::Lua),
            "haskell" | "hs" => Some(Language::Haskell),
            "ocaml" => Some(Language::Ocaml),
            "elixir" | "ex" | "exs" => Some(Language::Elixir),
            "julia" | "jl" => Some(Language::Julia),
            "powershell" | "pwsh" | "ps1" => Some(Language::Powershell),
            "fsharp" | "f#" | "fs" => Some(Language::FSharp),
            "erlang" | "erl" => Some(Language::Erlang),
            "pascal" => Some(Language::Pascal),
            "fortran" => Some(Language::Fortran),
            "commonlisp" | "common-lisp" | "lisp" | "cl" => Some(Language::CommonLisp),
            "solidity" | "sol" => Some(Language::Solidity),
            "vbnet" | "vb.net" | "vb" => Some(Language::VbNet),
            "nix" => Some(Language::Nix),
            "prisma" => Some(Language::Prisma),
            "graphql" | "gql" => Some(Language::Graphql),
            "proto" | "protobuf" => Some(Language::Proto),
            "razor" | "cshtml" => Some(Language::Razor),
            "sql" => Some(Language::Sql),
            _ => None,
        }
    }

    /// Languages handled by the shared heuristic adapter rather than a
    /// dedicated per-language adapter. Used to scope generic-tier
    /// resolution fallbacks.
    pub fn is_generic_tier(self) -> bool {
        matches!(
            self,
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
                | Language::Razor
        )
    }

    /// Canonical lowercase name used in JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            Language::TypeScript => "typescript",
            Language::Tsx => "tsx",
            Language::JavaScript => "javascript",
            Language::Jsx => "jsx",
            Language::Python => "python",
            Language::Go => "go",
            Language::Rust => "rust",
            Language::Kotlin => "kotlin",
            Language::Swift => "swift",
            Language::Java => "java",
            Language::CSharp => "csharp",
            Language::Php => "php",
            Language::Ruby => "ruby",
            Language::C => "c",
            Language::Cpp => "cpp",
            Language::Dart => "dart",
            Language::Scala => "scala",
            Language::R => "r",
            Language::Zig => "zig",
            Language::Matlab => "matlab",
            Language::GdScript => "gdscript",
            Language::Bash => "bash",
            Language::Markdown => "markdown",
            Language::Lua => "lua",
            Language::Haskell => "haskell",
            Language::Ocaml => "ocaml",
            Language::Elixir => "elixir",
            Language::Julia => "julia",
            Language::Powershell => "powershell",
            Language::FSharp => "fsharp",
            Language::Erlang => "erlang",
            Language::Pascal => "pascal",
            Language::Fortran => "fortran",
            Language::CommonLisp => "common_lisp",
            Language::Solidity => "solidity",
            Language::VbNet => "vbnet",
            Language::Nix => "nix",
            Language::Prisma => "prisma",
            Language::Graphql => "graphql",
            Language::Proto => "proto",
            Language::Razor => "razor",
            Language::Sql => "sql",
        }
    }

    /// Human-readable display name.
    pub fn display_name(self) -> &'static str {
        match self {
            Language::TypeScript => "TypeScript",
            Language::Tsx => "TSX",
            Language::JavaScript => "JavaScript",
            Language::Jsx => "JSX",
            Language::Python => "Python",
            Language::Go => "Go",
            Language::Rust => "Rust",
            Language::Kotlin => "Kotlin",
            Language::Swift => "Swift",
            Language::Java => "Java",
            Language::CSharp => "C#",
            Language::Php => "PHP",
            Language::Ruby => "Ruby",
            Language::C => "C",
            Language::Cpp => "C++",
            Language::Dart => "Dart",
            Language::Scala => "Scala",
            Language::R => "R",
            Language::Zig => "Zig",
            Language::Matlab => "Matlab",
            Language::GdScript => "GDScript",
            Language::Bash => "Bash",
            Language::Markdown => "Markdown",
            Language::Lua => "Lua",
            Language::Haskell => "Haskell",
            Language::Ocaml => "OCaml",
            Language::Elixir => "Elixir",
            Language::Julia => "Julia",
            Language::Powershell => "PowerShell",
            Language::FSharp => "F#",
            Language::Erlang => "Erlang",
            Language::Pascal => "Pascal",
            Language::Fortran => "Fortran",
            Language::CommonLisp => "Common Lisp",
            Language::Solidity => "Solidity",
            Language::VbNet => "VB.NET",
            Language::Nix => "Nix",
            Language::Prisma => "Prisma",
            Language::Graphql => "GraphQL",
            Language::Proto => "Protocol Buffers",
            Language::Razor => "Razor",
            Language::Sql => "SQL",
        }
    }

    /// Whether this is one of the six primary target languages. TSX/JS/JSX
    /// are companions covered by the TypeScript and JavaScript adapters.
    pub fn is_primary(self) -> bool {
        Self::PRIMARY.contains(&self)
    }

    pub fn family(self) -> LanguageFamily {
        match self {
            Language::TypeScript | Language::Tsx | Language::JavaScript | Language::Jsx => {
                LanguageFamily::EcmaScript
            }
            Language::Python => LanguageFamily::Python,
            Language::Go => LanguageFamily::Go,
            Language::Rust => LanguageFamily::Rust,
            Language::Kotlin => LanguageFamily::Kotlin,
            Language::Swift => LanguageFamily::Swift,
            Language::Java => LanguageFamily::Java,
            Language::CSharp => LanguageFamily::CSharp,
            Language::Php => LanguageFamily::Php,
            Language::Ruby => LanguageFamily::Ruby,
            Language::C => LanguageFamily::C,
            Language::Cpp => LanguageFamily::Cpp,
            Language::Dart => LanguageFamily::Dart,
            Language::Scala => LanguageFamily::Scala,
            Language::R => LanguageFamily::R,
            Language::Zig => LanguageFamily::Zig,
            Language::Matlab => LanguageFamily::Matlab,
            Language::GdScript => LanguageFamily::GdScript,
            Language::Bash => LanguageFamily::Bash,
            Language::Markdown => LanguageFamily::Markdown,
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
            | Language::Razor
            | Language::Sql => LanguageFamily::Other,
        }
    }
}
