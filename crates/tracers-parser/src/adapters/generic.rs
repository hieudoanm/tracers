//! Generic tree-sitter adapter for languages without a hand-written
//! extractor.
//!
//! Walks the syntax tree and emits symbols for nodes whose kind name
//! matches declaration-ish patterns (`function_declaration`, `class_def`,
//! `interface_item`, …) across the grammars of the newer languages
//! (Lua, Haskell, OCaml, Elixir, Julia, PowerShell, F#, Erlang, Pascal,
//! Fortran, Common Lisp, Solidity, Apex, VB.NET, Nix, Prisma, GraphQL,
//! Protocol Buffers, SQL, Svelte, Vue, Razor, COBOL).
//!
//! This is deliberately syntax-only: symbols and their nesting are
//! captured, but call/import edges are not inferred — resolution for
//! these languages is `syntax_only` at best. Hand-written adapters can
//! replace this module per language as semantic coverage grows.

use tree_sitter::{Node as TsNode, Tree};

use tracers_core::{Language, NodeKind};

use crate::syntax::ParsedFile;
use crate::util::{SyntaxBuilder, named_children};

/// Node-kind substrings that look like declarations but are actually
/// references/calls — never emit symbols for these.
const REFERENCE_MARKERS: &[&str] = &[
    "call",
    "invocation",
    "application",
    "reference",
    "pointer",
    "qualified",
    "selector",
    "argument",
];

/// Node kinds that carry a declaration marker (`*_definition`,
/// `*_declaration`, `*_statement`, …) or are bare declaration words.
/// Kinds like `named_type`, `function_type` or `enum_value` are references,
/// not declarations, and are rejected.
fn declish(k: &str) -> bool {
    const STRUCTURAL: &[&str] = &[
        "definition",
        "declaration",
        "decl",
        "statement",
        "spec",
        "item",
        "body",
        "header",
        "program",
        "unit",
        "primary",
        "signature",
        "prototype",
        "macro",
        "rule",
        "clause",
        "binding",
        "implementation",
        "alias",
        "heading",
        "defproc",
    ];
    STRUCTURAL.iter().any(|m| k.contains(m))
        || matches!(
            k,
            "function"
                | "method"
                | "def"
                | "subroutine"
                | "procedure"
                | "class"
                | "struct"
                | "interface"
                | "trait"
                | "enum"
                | "module"
                | "namespace"
                | "package"
                | "type"
                | "message"
                | "contract"
                | "service"
                | "object"
                | "property"
                | "field"
                | "attribute"
                | "constant"
                | "variable"
        )
}

/// Map a tree-sitter node kind to a symbol kind, or `None`.
fn classify(kind: &str) -> Option<NodeKind> {
    let k = kind.to_ascii_lowercase();
    if REFERENCE_MARKERS.iter().any(|m| k.contains(m)) || !declish(&k) {
        return None;
    }
    let candidate = if k == "value_definition" || k == "fun_decl" || k.contains("defproc") {
        NodeKind::Function
    } else if k.contains("constructor") || k.contains("initializer") {
        NodeKind::Constructor
    } else if k.contains("method") {
        NodeKind::Method
    } else if k.contains("function")
        || k.contains("subroutine")
        || k.contains("procedure")
        || k == "def"
        || k.ends_with("_def")
        || k.contains("defun")
        || k.contains("defmacro")
        || k.contains("defn")
        || k.contains("lambda")
    {
        NodeKind::Function
    } else if k.contains("interface") {
        NodeKind::Interface
    } else if k.contains("trait") {
        NodeKind::Trait
    } else if k.contains("protocol") {
        NodeKind::Interface
    } else if k.contains("class") || k.contains("contract") || k.contains("service") {
        NodeKind::Class
    } else if k.contains("struct") {
        NodeKind::Struct
    } else if k.contains("enum") {
        NodeKind::Enum
    } else if k.contains("message") || (k.contains("object") && k.contains("type")) {
        NodeKind::Struct
    } else if k.contains("namespace") {
        NodeKind::Namespace
    } else if k.contains("module") {
        NodeKind::Module
    } else if k.contains("package") {
        NodeKind::Package
    } else if k.contains("type") && !k.contains("prototype") {
        NodeKind::Type
    } else if k.contains("property") || k.contains("field") || k.contains("attribute") {
        NodeKind::Property
    } else if k.contains("constant") || k.contains("const_") {
        NodeKind::Constant
    } else {
        return None;
    };
    Some(candidate)
}

/// Kinds whose subtrees can hold the declared name. Type references,
/// arguments and parameters are deliberately excluded so nested type
/// annotations (`user: User`, `x::Float64`) never supply a name.
fn name_container(kind: &str) -> bool {
    let k = kind.to_ascii_lowercase();
    k.contains("identifier")
        || k.contains("name")
        || k.contains("binding")
        || matches!(
            k.as_str(),
            "signature"
                | "type_head"
                | "declarator"
                | "entity"
                | "head"
                | "left"
                | "pattern"
                | "target"
                | "statement"
                | "definition"
                | "declaration"
                | "spec"
                | "body"
                | "variable"
                | "atom"
                | "value_name"
                | "type_binding"
                | "type_constructor"
                | "declproc"
                | "function_clause"
        )
}

/// Extract a display name for a declaration node: the `name` field first,
/// then `declarator`/`signature`/`type_head` children, then identifier-ish
/// named children — all shallow, never descending into type references.
fn extract_name<'a>(builder: &SyntaxBuilder<'a>, node: TsNode<'_>) -> Option<String> {
    for field in ["name", "declarator", "definition", "type_head", "entity"] {
        if let Some(child) = crate::util::child_field(node, field) {
            if let Some(name) = name_from(builder, child) {
                return Some(name);
            }
        }
    }
    // Signatures wrap the callee in a call expression (`mean(xs)`); the name
    // is the first identifier outside the argument list.
    if let Some(sig) = crate::util::child_field(node, "signature") {
        if let Some(name) = signature_name(builder, sig) {
            return Some(name);
        }
    }
    for child in named_children(node) {
        if child.kind() == "signature" {
            if let Some(name) = signature_name(builder, child) {
                return Some(name);
            }
        } else if name_container(child.kind()) {
            if let Some(name) = name_from(builder, child) {
                return Some(name);
            }
        }
    }
    // One more bounded pass into name containers (e.g. `signature` wrapping
    // the identifier one level deeper).
    for child in named_children(node) {
        if !name_container(child.kind()) {
            continue;
        }
        for grandchild in named_children(child) {
            if name_container(grandchild.kind()) {
                if let Some(name) = name_from(builder, grandchild) {
                    return Some(name);
                }
            }
        }
    }
    None
}

/// First identifier inside a signature node, skipping argument lists and
/// parameter declarations (e.g. Julia `function mean(xs)` → `mean`).
fn signature_name(builder: &SyntaxBuilder<'_>, node: TsNode<'_>) -> Option<String> {
    fn dfs<'b>(builder: &SyntaxBuilder<'b>, node: TsNode<'_>, depth: usize) -> Option<String> {
        if depth > 6 {
            return None;
        }
        let k = node.kind().to_ascii_lowercase();
        if k.contains("argument") || k.contains("parameter") || k.ends_with("_list") {
            return None;
        }
        if k.contains("identifier") || k.contains("name") {
            let text = builder.text(node).trim();
            if is_plausible_name(text) {
                return Some(text.to_string());
            }
        }
        for child in named_children(node) {
            if let Some(name) = dfs(builder, child, depth + 1) {
                return Some(name);
            }
        }
        None
    }
    dfs(builder, node, 0)
}

fn name_from(builder: &SyntaxBuilder<'_>, node: TsNode<'_>) -> Option<String> {
    // Dotted/qualified names (`M.add`, `Foo::bar`): join identifier leaves —
    // only for name-expression kinds, never signatures or parameter lists.
    let k = node.kind().to_ascii_lowercase();
    let name_expr = [
        "index",
        "field",
        "member",
        "attribute",
        "scoped",
        "qualified",
        "entity",
        "head",
    ]
    .iter()
    .any(|m| k.contains(m));
    if name_expr && !node.kind().contains("identifier") {
        let mut parts: Vec<&str> = Vec::new();
        collect_identifiers(builder, node, &mut parts, 0);
        if parts.len() > 1 {
            let joined = parts.join(".");
            if is_plausible_name(&joined) {
                return Some(joined);
            }
        }
    }
    // A declarator may itself wrap the real name.
    let nk = node.kind().to_ascii_lowercase();
    if nk.contains("identifier") || nk.ends_with("_name") || nk == "name" || nk == "atom" {
        let text = builder.text(node).trim();
        if is_plausible_name(text) {
            return Some(text.to_string());
        }
    }
    if let Some(inner) = crate::util::child_field(node, "name") {
        let text = builder.text(inner).trim();
        if is_plausible_name(text) {
            return Some(text.to_string());
        }
    }
    for child in named_children(node) {
        let ck = child.kind().to_ascii_lowercase();
        if ck.contains("identifier") || ck.contains("name") {
            let text = builder.text(child).trim();
            if is_plausible_name(text) {
                return Some(text.to_string());
            }
        }
    }
    None
}

fn collect_identifiers<'a>(
    builder: &SyntaxBuilder<'a>,
    node: TsNode<'_>,
    out: &mut Vec<&'a str>,
    depth: usize,
) {
    if depth > 6 || out.len() > 8 {
        return;
    }
    if node.kind().contains("identifier") {
        let text = builder.text(node).trim();
        if is_plausible_name(text) {
            out.push(builder.text(node).trim());
        }
        return;
    }
    for child in named_children(node) {
        collect_identifiers(builder, child, out, depth + 1);
    }
}

fn is_plausible_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 200
        && !text.contains('\n')
        && !text.contains(' ')
        && text
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '#')
}

pub fn parse(language: Language, path: &str, source: &str, tree: &Tree) -> ParsedFile {
    let mut builder = SyntaxBuilder::new(source, language, path);
    walk(&mut builder, tree.root_node());
    builder.finish()
}

/// Language-specific declaration forms the generic kind heuristics
/// cannot see: Elixir `def`/`defmodule` macros, Lisp `defun`-style lists,
/// and Nix `name = value` bindings.
fn special_decl(builder: &mut SyntaxBuilder<'_>, node: TsNode<'_>) -> Option<(NodeKind, String)> {
    let language = builder.language;
    let k = node.kind();
    match language {
        Language::Elixir if k == "call" => {
            let head = named_children(node).into_iter().next()?;
            let head_text = builder.text(head).trim();
            let (kind, _) = match head_text {
                "defmodule" | "defprotocol" => (NodeKind::Module, ()),
                "defimpl" | "defexception" => (NodeKind::Class, ()),
                "defstruct" => (NodeKind::Struct, ()),
                "def" | "defp" | "defmacro" | "defmacrop" | "defguard" | "defguardp"
                | "defdelegate" => (NodeKind::Function, ()),
                _ => return None,
            };
            // The declared name is the first non-head argument.
            let name_node = named_children(node).into_iter().nth(1)?;
            let name = builder.text(name_node).trim().to_string();
            if is_plausible_name(&name) {
                Some((kind, name))
            } else {
                None
            }
        }
        Language::CommonLisp if k == "list_lit" => {
            let head = named_children(node).into_iter().next()?;
            let head_text = builder.text(head).trim();
            let kind = match head_text {
                "defun" | "defmacro" | "defmethod" | "defgeneric" | "defun-inline" | "define"
                | "define-syntax" => NodeKind::Function,
                "defstruct" => NodeKind::Struct,
                "defclass" => NodeKind::Class,
                "defpackage" => NodeKind::Package,
                "definterface" => NodeKind::Interface,
                "deftype" => NodeKind::Type,
                "defvar" | "defparameter" | "defconstant" | "defglobal" => NodeKind::Constant,
                _ => return None,
            };
            // Name is the first symbol after the head.
            let mut it = named_children(node).into_iter();
            let _ = it.next();
            for child in it {
                let text = builder.text(child).trim();
                if is_plausible_name(text) {
                    return Some((kind, text.to_string()));
                }
                // Lists like (defun name (args) ...) wrap the name in a
                // sublist for defstruct/defclass — descend one level.
                if child.kind() == "list_lit" {
                    for inner in named_children(child) {
                        let t = builder.text(inner).trim();
                        if is_plausible_name(t) {
                            return Some((kind, t.to_string()));
                        }
                    }
                }
            }
            None
        }
        Language::Nix if k == "binding" => {
            // `name = expr;` — name lives in the attrpath.
            let attrpath = named_children(node)
                .into_iter()
                .find(|c| c.kind().contains("attrpath") || c.kind().contains("attr"))?;
            let name_node = named_children(attrpath).into_iter().next()?;
            let name = builder.text(name_node).trim().to_string();
            if !is_plausible_name(&name) {
                return None;
            }
            let is_fn = named_children(node)
                .iter()
                .any(|c| c.kind().contains("function"));
            Some((
                if is_fn {
                    NodeKind::Function
                } else {
                    NodeKind::Variable
                },
                name,
            ))
        }
        _ => None,
    }
}

fn walk(builder: &mut SyntaxBuilder<'_>, node: TsNode<'_>) {
    if let Some((kind, name)) = special_decl(builder, node) {
        let local_id = builder.add_symbol(kind, name, node, None, false);
        builder.push(local_id);
        for child in named_children(node) {
            walk(builder, child);
        }
        builder.pop();
        return;
    }
    // Type *references* (e.g. GraphQL field return types) sit inside member
    // definitions — only declarations count as symbols.
    let parent_kind = node.parent().map(|p| p.kind()).unwrap_or("");
    let is_type_ref = matches!(
        node.kind(),
        "type" | "named_type" | "type_identifier" | "type_name" | "user_type"
    ) && (parent_kind.contains("field")
        || parent_kind.contains("argument")
        || parent_kind.contains("property")
        || parent_kind.contains("parameter"));
    if is_type_ref {
        for child in named_children(node) {
            walk(builder, child);
        }
        return;
    }
    if let Some(kind) = classify(node.kind()) {
        if let Some(name) = extract_name(builder, node) {
            let local_id = builder.add_symbol(kind, name, node, None, false);
            builder.push(local_id);
            for child in named_children(node) {
                walk(builder, child);
            }
            builder.pop();
            return;
        }
    }
    for child in named_children(node) {
        walk(builder, child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SyntaxParser;

    /// Each new language must parse a minimal snippet into at least one
    /// symbol — guards grammar API drift and adapter regressions.
    #[test]
    fn generic_adapter_extracts_symbols() {
        let cases: &[(Language, &str)] = &[
            (
                Language::Lua,
                "local M = {}\nfunction M.add(a, b) return a + b end\n",
            ),
            (
                Language::Haskell,
                "module Main where\nadd :: Int -> Int -> Int\nadd a b = a + b\n",
            ),
            (
                Language::Ocaml,
                "let add a b = a + b\ntype shape = Circle of float\n",
            ),
            (
                Language::Elixir,
                "defmodule Math do\n  def add(a, b), do: a + b\nend\n",
            ),
            (
                Language::Julia,
                "module Stats\nfunction mean(xs)\n sum(xs)\nend\nend\n",
            ),
            (
                Language::Powershell,
                "function Add-Numbers($a, $b) { return $a + $b }\n",
            ),
            (Language::FSharp, "module Math\nlet add a b = a + b\n"),
            (
                Language::Erlang,
                "-module(math).\n-export([add/2]).\nadd(A, B) -> A + B.\n",
            ),
            (
                Language::Pascal,
                "program Hello;\nfunction Add(a, b: Integer): Integer;\nbegin\n  Add := a + b;\nend;\nbegin\nend.\n",
            ),
            (
                Language::Fortran,
                "program demo\ncontains\nsubroutine hello()\nend subroutine\nend program\n",
            ),
            (
                Language::CommonLisp,
                "(defun add (a b) (+ a b))\n(defstruct point x y)\n",
            ),
            (
                Language::Solidity,
                "contract Token {\n  function transfer(address to, uint amount) public {}\n}\n",
            ),
            (
                Language::VbNet,
                "Module Math\n  Function Add(a As Integer, b As Integer) As Integer\n    Return a + b\n  End Function\nEnd Module\n",
            ),
            (
                Language::Nix,
                "{ pkgs }:\n{\n  hello = pkgs.writeShellScript \"hello\" \"echo hi\";\n}\n",
            ),
            (
                Language::Prisma,
                "model User {\n  id Int @id\n  name String\n}\n",
            ),
            (
                Language::Graphql,
                "type Query {\n  user(id: ID!): User\n}\ntype User {\n  id: ID!\n}\n",
            ),
            (
                Language::Proto,
                "syntax = \"proto3\";\nmessage User {\n  string name = 1;\n}\nservice UserService {\n  rpc GetUser(User) returns (User);\n}\n",
            ),
            (
                Language::Razor,
                "@functions {\n  int Add(int a, int b) { return a + b; }\n}\n",
            ),
        ];
        let mut parser = SyntaxParser::new().unwrap();
        let mut failures = Vec::new();
        for (language, source) in cases {
            let parsed = parser.parse("test", *language, source).unwrap();
            if parsed.symbols.is_empty() {
                failures.push(language.as_str());
            }
        }
        assert!(
            failures.is_empty(),
            "no symbols extracted for: {failures:?}"
        );
    }
}
