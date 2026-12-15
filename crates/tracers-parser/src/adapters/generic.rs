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

use crate::syntax::{CallKind, HeritageRelation, ImportData, ParsedFile};
use crate::util::{SyntaxBuilder, child_field, named_children, range};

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
/// Per-language kind tables for grammar node kinds the generic substring
/// rules misclassify. Consulted before `classify`:
/// - `Some(Some(kind))` — declare a symbol of `kind`
/// - `Some(None)` — suppress symbol extraction for this node (children are
///   still walked for edges/nested declarations)
/// - `None` — fall through to the generic heuristics
fn kind_override(language: Language, kind: &str) -> Option<Option<NodeKind>> {
    let k = kind.to_ascii_lowercase();
    let sym = |k: NodeKind| Some(Some(k));
    let skip = || Some(None);
    match language {
        // Verified against tree-sitter-graphql node kinds.
        Language::Graphql => match k.as_str() {
            "object_type_definition" | "object_type_extension" => sym(NodeKind::Class),
            "input_object_type_definition" => sym(NodeKind::Struct),
            "interface_type_definition" => sym(NodeKind::Interface),
            "enum_type_definition" => sym(NodeKind::Enum),
            "scalar_type_definition" | "union_type_definition" => sym(NodeKind::Type),
            "field_definition" | "input_value_definition" => sym(NodeKind::Property),
            "union_member_types"
            | "enum_value_definition"
            | "enum_value"
            | "named_type"
            | "non_null_type"
            | "list_type"
            | "type"
            | "name"
            | "fields_definition"
            | "input_fields_definition"
            | "arguments_definition"
            | "enum_values_definition"
            | "document"
            | "definition"
            | "type_system_definition"
            | "type_definition" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-prisma node kinds.
        Language::Prisma => match k.as_str() {
            "model_declaration" | "view_declaration" => sym(NodeKind::Struct),
            "enum_declaration" => sym(NodeKind::Enum),
            "type_declaration" => sym(NodeKind::Type),
            "column_declaration" => sym(NodeKind::Property),
            "enumeral" | "enum_block" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-proto node kinds.
        Language::Proto => match k.as_str() {
            "message" => sym(NodeKind::Struct),
            "enum" => sym(NodeKind::Enum),
            "enum_field" => sym(NodeKind::Constant),
            "service" => sym(NodeKind::Interface),
            "rpc" => sym(NodeKind::Function),
            "field" => sym(NodeKind::Property),
            "message_name"
            | "enum_name"
            | "service_name"
            | "rpc_name"
            | "message_or_enum_type"
            | "message_body"
            | "enum_body"
            | "type"
            | "field_number"
            | "int_lit"
            | "octal_lit"
            | "decimal_lit"
            | "oneof"
            | "oneof_field"
            | "package"
            | "import"
            | "option"
            | "syntax" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-solidity node kinds.
        Language::Solidity => match k.as_str() {
            "library_declaration" => sym(NodeKind::Module),
            "contract_declaration" => sym(NodeKind::Class),
            "interface_declaration" => sym(NodeKind::Interface),
            "struct_declaration" => sym(NodeKind::Struct),
            "enum_declaration" => sym(NodeKind::Enum),
            "state_variable_declaration" | "struct_member" => sym(NodeKind::Property),
            "function_definition" | "event_definition" | "modifier_definition" => {
                sym(NodeKind::Function)
            }
            "enum_value" => sym(NodeKind::Constant),
            "parameter"
            | "type_name"
            | "primitive_type"
            | "user_defined_type_name"
            | "visibility"
            | "state_mutability"
            | "return_type_definition"
            | "function_body"
            | "contract_body"
            | "struct_body"
            | "enum_body"
            | "source_unit" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-haskell node kinds.
        Language::Haskell => match k.as_str() {
            "data_type" | "newtype" | "type_synonym" => sym(NodeKind::Type),
            "class" => sym(NodeKind::Trait),
            "instance" => sym(NodeKind::Module),
            "bind" => sym(NodeKind::Function),
            "module" => sym(NodeKind::Module),
            "signature"
            | "function"
            | "name"
            | "field"
            | "variable"
            | "apply"
            | "match"
            | "constructor"
            | "data_constructor"
            | "prefix"
            | "newtype_constructor"
            | "type_params"
            | "class_declarations"
            | "data_constructors"
            | "unit"
            | "literal"
            | "string"
            | "number"
            | "infix"
            | "export"
            | "import"
            | "header" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-ocaml node kinds.
        Language::Ocaml => match k.as_str() {
            "type_definition" => sym(NodeKind::Type),
            "class_definition" => sym(NodeKind::Class),
            "module_definition" => sym(NodeKind::Module),
            "value_definition" => sym(NodeKind::Function),
            "constructor_declaration" => sym(NodeKind::Constructor),
            // `*_binding` wrappers duplicate their `*_definition` parent.
            "type_binding" | "class_binding" | "module_binding" => skip(),
            "parameter"
            | "value_pattern"
            | "value_path"
            | "value_name"
            | "type_constructor"
            | "constructor_name"
            | "module_name"
            | "class_name"
            | "object_expression"
            | "structure"
            | "variant_declaration" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-fsharp node kinds.
        Language::FSharp => match k.as_str() {
            "union_type_defn" => sym(NodeKind::Enum),
            "anon_type_defn" => sym(NodeKind::Class),
            "module_defn" => sym(NodeKind::Module),
            "member_defn" => sym(NodeKind::Method),
            "function_or_value_defn" => sym(NodeKind::Function),
            "type_definition"
            | "type_name"
            | "union_type_cases"
            | "union_type_case"
            | "primary_constr_args"
            | "type_extension_elements"
            | "method_or_prop_defn"
            | "property_or_ident"
            | "function_declaration_left"
            | "argument_patterns"
            | "long_identifier"
            | "long_identifier_or_op"
            | "identifier_pattern"
            | "value_declaration_left"
            | "declaration_expression"
            | "file" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-powershell node kinds.
        Language::Powershell => match k.as_str() {
            "function_statement" => sym(NodeKind::Function),
            "class_statement" => sym(NodeKind::Class),
            "class_method_definition" => sym(NodeKind::Method),
            "class_property_definition" => sym(NodeKind::Property),
            "type_literal"
            | "type_spec"
            | "type_name"
            | "type_identifier"
            | "simple_name"
            | "variable"
            | "parameter_list"
            | "script_parameter"
            | "param_block"
            | "script_block"
            | "statement_list"
            | "program"
            | "assignment_expression"
            | "pipeline"
            | "pipeline_chain"
            | "left_assignment_expression"
            | "logical_expression"
            | "bitwise_expression"
            | "comparison_expression"
            | "additive_expression"
            | "multiplicative_expression"
            | "format_expression"
            | "range_expression"
            | "array_literal_expression"
            | "unary_expression"
            | "integer_literal"
            | "decimal_integer_literal" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-erlang node kinds.
        Language::Erlang => match k.as_str() {
            "fun_decl" => sym(NodeKind::Function),
            "record_decl" => sym(NodeKind::Struct),
            "module_attribute" => sym(NodeKind::Module),
            "function_clause" | "export_attribute" | "fa" | "record_field" | "atom" | "var"
            | "expr_args" | "clause_body" | "binary_op_expr" | "integer" | "arity" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-pascal node kinds.
        Language::Pascal => match k.as_str() {
            "defProc" => sym(NodeKind::Function),
            "declType" => sym(NodeKind::Type),
            "declField" => sym(NodeKind::Property),
            "declProc" | "declArgs" | "declArg" | "typeref" | "block" | "kProgram"
            | "moduleName" | "declTypes" | "kType" | "kEq" | "declClass" | "kRecord" | "kEnd"
            | "kBegin" | "kProcedure" | "kFunction" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-fortran node kinds.
        Language::Fortran => match k.as_str() {
            "subroutine" | "function" | "subroutine_statement" | "function_statement" => {
                sym(NodeKind::Function)
            }
            "variable_declaration" => sym(NodeKind::Variable),
            "program_statement"
            | "name"
            | "implicit_statement"
            | "none"
            | "internal_procedures"
            | "contains_statement"
            | "end_subroutine_statement"
            | "end_program_statement"
            | "end_function_statement"
            | "intrinsic_type"
            | "identifier" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-commonlisp node kinds: `defun` &
        // friends are plain `list_lit` nodes whose head is a `sym_lit`.
        Language::CommonLisp => match k.as_str() {
            "defun" | "defmacro" | "defmethod" | "defgeneric" | "define" | "define-syntax" => {
                sym(NodeKind::Function)
            }
            "defclass" => sym(NodeKind::Class),
            "defstruct" => sym(NodeKind::Struct),
            "deftype" => sym(NodeKind::Type),
            "defpackage" => sym(NodeKind::Package),
            "definterface" => sym(NodeKind::Interface),
            "defvar" | "defparameter" | "defconstant" | "defglobal" => sym(NodeKind::Variable),
            "defun_header" | "lambda" | "flet" | "labels" | "macrolet" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-vb node kinds.
        Language::VbNet => match k.as_str() {
            "class_block" => sym(NodeKind::Class),
            "module_block" => sym(NodeKind::Module),
            "method_declaration" => sym(NodeKind::Method),
            "property_declaration" => sym(NodeKind::Property),
            "type_declaration" | "modifiers" | "modifier" | "identifier" | "parameter_list"
            | "as_clause" | "type" | "primitive_type" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-lua node kinds.
        Language::Lua => match k.as_str() {
            "function_declaration" => sym(NodeKind::Function),
            "variable_declaration" => sym(NodeKind::Variable),
            "local_variable_declaration" => sym(NodeKind::Variable),
            _ => None,
        },
        // Verified against tree-sitter-julia node kinds.
        Language::Julia => match k.as_str() {
            "module_definition" => sym(NodeKind::Module),
            "function_definition" => sym(NodeKind::Function),
            "struct_definition" => sym(NodeKind::Struct),
            "signature" | "call_expression" | "argument_list" | "export_statement"
            | "typed_expression" | "type_head" => skip(),
            _ => None,
        },
        // Verified against tree-sitter-rust? no — razor kinds verified
        // against tree-sitter-razor.
        Language::Razor => match k.as_str() {
            "property_declaration" => sym(NodeKind::Property),
            "razor_model_directive"
            | "qualified_name"
            | "razor_block"
            | "razor_implicit_expression"
            | "member_access_expression"
            | "element"
            | "accessor_list"
            | "accessor_declaration"
            | "modifier"
            | "predefined_type"
            | "identifier" => skip(),
            _ => None,
        },
        _ => None,
    }
}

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
                | "module_id"
                | "module_name"
                | "function_name"
                | "class_name"
                | "rpc_name"
                | "service_name"
                | "enum_name"
                | "message_name"
                | "simple_name"
                | "enum_value"
                | "defun_header"
                | "sym_lit"
                | "function_declaration_left"
                | "value_declaration_left"
                | "method_or_prop_defn"
                | "property_or_ident"
                | "variable_list"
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
    // A declarator may itself wrap the real name. Leaf name-containers
    // (`variable`, `module_id`, `simple_name`, `enum_value`, …) carry the
    // name as their own text.
    let nk = node.kind().to_ascii_lowercase();
    let leaf_name = name_container(&nk) && named_children(node).is_empty();
    if nk.contains("identifier")
        || nk.ends_with("_name")
        || nk == "name"
        || nk == "atom"
        || leaf_name
    {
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
        if name_container(&ck) {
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
    let ck = node.kind().to_ascii_lowercase();
    if ck.contains("identifier")
        || ck.contains("alias")
        || ck == "atom"
        || ck.contains("constant")
        || ck == "variable"
        || ck.contains("field")
    {
        let text = builder.text(node).trim();
        if is_plausible_name(text) {
            out.push(text);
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
            .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '#' || c == '*')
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
            // The declared name is the first non-head argument; for
            // `def run(x)` that node's text is `run(x)` — cut the params.
            let name_node = named_children(node).into_iter().nth(1)?;
            let raw = builder.text(name_node);
            let name = raw
                .split(['(', ' ', '\n', '\t', ','])
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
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

// ── edge extraction (calls / imports / type refs / heritage) ─────────────

/// Node kinds that denote a call site across the generic grammars.
/// `call_argument`-style kinds contain "call" but are argument lists,
/// not call sites — every argument would otherwise emit a phantom call.
fn is_call_kind(k: &str) -> bool {
    (k.contains("call") || k.contains("invocation") || k == "apply" || k == "application")
        && !k.contains("argument")
        && !k.contains("signature")
        && !k.contains("type")
}

/// True when `node` sits inside an attribute/annotation/decorator/directive
/// argument list (`@default(x)`, `@relation(...)`, GraphQL `@dir(...)`) —
/// those parens are directive arguments, not function calls. A declaration
/// kind encountered first means the attribute wraps the whole definition
/// (decorated functions), so body calls stay live.
fn in_attribute_context(node: TsNode<'_>) -> bool {
    let mut current = node.parent();
    let mut depth = 0;
    while let Some(ancestor) = current {
        if depth > 8 {
            return false;
        }
        let k = ancestor.kind().to_ascii_lowercase();
        if k.contains("declaration")
            || k.contains("definition")
            || k.contains("function")
            || k.contains("method")
            || k.contains("signature")
        {
            return false;
        }
        if k.contains("attribute")
            || k.contains("annotation")
            || k.contains("decorator")
            || k.contains("directive")
        {
            return true;
        }
        current = ancestor.parent();
        depth += 1;
    }
    false
}

/// Node kinds that denote an import/require/use statement.
fn is_import_kind(k: &str) -> bool {
    let k = k.to_ascii_lowercase();
    k.contains("import")
        || k.contains("require")
        || k.starts_with("use_")
        || k == "use"
        || k.starts_with("open_")
        || k == "open"
        || (k.contains("include") && !k.contains("declaration"))
}

/// Node kinds that reference a type without declaring one.
fn is_type_ref_kind(k: &str) -> bool {
    let k = k.to_ascii_lowercase();
    matches!(
        k.as_str(),
        "user_type"
            | "type_identifier"
            | "named_type"
            | "class_type"
            | "interface_type"
            | "type_name"
            | "generic_type"
            | "simple_type"
            | "reference_type"
            | "type_reference"
    )
}

/// Node kinds carrying heritage clauses (superclass / interface lists).
fn is_heritage_kind(k: &str) -> bool {
    let k = k.to_ascii_lowercase();
    k.contains("heritage")
        || k.contains("superclass")
        || k.contains("extends")
        || k.contains("implements")
        || k.contains("inherit")
}

const LISP_DEF_HEADS: &[&str] = &[
    "defun",
    "defmacro",
    "defmethod",
    "defgeneric",
    "defun-inline",
    "define",
    "define-syntax",
    "defstruct",
    "defclass",
    "defpackage",
    "definterface",
    "deftype",
    "defvar",
    "defparameter",
    "defconstant",
    "defglobal",
    "lambda",
    "flet",
    "labels",
    "macrolet",
];

const CALL_KEYWORDS: &[&str] = &[
    "if",
    "for",
    "while",
    "until",
    "return",
    "fn",
    "func",
    "function",
    "def",
    "do",
    "end",
    "then",
    "else",
    "elsif",
    "unless",
    "case",
    "cond",
    "when",
    "and",
    "or",
    "not",
    "lambda",
    "proc",
    "fun",
    "match",
    "with",
    "try",
    "catch",
    "finally",
    "raise",
    "assert",
    "throw",
    "let",
    "var",
    "val",
    "const",
    "local",
    "global",
    "static",
    "public",
    "private",
    "protected",
    "async",
    "await",
    "yield",
    "new",
    "delete",
    "typeof",
    "sizeof",
    "module",
    "package",
    "class",
    "struct",
    "interface",
    "enum",
    "trait",
    "type",
    "impl",
    "extends",
    "implements",
    "record",
    "data",
    "object",
    "init",
    "constructor",
    "self",
    "this",
    "super",
    "base",
    "true",
    "false",
    "nil",
    "null",
    "none",
    "as",
    "is",
    "in",
    "of",
    "to",
    "from",
    "by",
    "on",
    "off",
    "quote",
    "function.",
    "fun.",
    "end)",
    "begin",
    "repeat",
    "loop",
    "goto",
    "break",
    "continue",
    "pass",
    "print",
    "echo",
    "eval",
    "exec",
    "spawn",
    "fork",
    "select",
    "receive",
    "send",
    "call",
    "apply",
    "map",
    "filter",
    "reduce",
];

fn is_keyword(name: &str) -> bool {
    CALL_KEYWORDS.contains(&name.to_ascii_lowercase().as_str())
}

/// True when `node` sits inside a declaration signature/type-head — the
/// `mean(xs)` inside `function mean(xs)` is the declaration name, not a
/// call site.
fn inside_signature(node: TsNode<'_>) -> bool {
    let mut current = node.parent();
    for _ in 0..4 {
        let Some(n) = current else { return false };
        let k = n.kind().to_ascii_lowercase();
        if k.contains("signature") || k.contains("type_head") || k.contains("parameters") {
            return true;
        }
        current = n.parent();
    }
    false
}

/// First plausible callee name + optional dotted receiver from a call node.
fn call_parts<'a>(
    builder: &SyntaxBuilder<'a>,
    node: TsNode<'_>,
) -> Option<(Option<String>, String, String)> {
    // Lisp: `(f a b)` — head symbol is the callee; skip params-position lists.
    if node.kind() == "list_lit" && builder.language == Language::CommonLisp {
        if is_lisp_params(builder, node) {
            return None;
        }
        let head = named_children(node).into_iter().next()?;
        let name = builder.text(head).trim();
        if !is_plausible_name(name) || name.len() < 2 || is_keyword(name) {
            return None;
        }
        let full = collapse_ws(builder.text(node));
        return Some((None, name.to_string(), full));
    }
    if inside_signature(node) {
        return None;
    }
    // Callee = `function`/`name` field, else first named child that isn't
    // an argument/parameter block.
    let callee = child_field(node, "function")
        .or_else(|| child_field(node, "name"))
        .or_else(|| {
            named_children(node).into_iter().find(|c| {
                let k = c.kind().to_ascii_lowercase();
                !(k.contains("argument") || k.contains("parameter") || k.contains("block"))
            })
        })?;
    let mut parts: Vec<&str> = Vec::new();
    collect_identifiers(builder, callee, &mut parts, 0);
    // Dotted receivers: `a.b.c()` → receiver `a.b`, name `c`.
    let name = parts.last().copied()?;
    if !is_plausible_name(name) || is_keyword(name) {
        return None;
    }
    let receiver = if parts.len() > 1 {
        Some(parts[..parts.len() - 1].join("."))
    } else {
        None
    };
    let full = collapse_ws(builder.text(callee));
    Some((receiver, name.to_string(), full))
}

/// A `list_lit` is a parameter list when it's the first list child of a
/// `defun`/`lambda`-style form — `(a b)` in `(defun f (a b) ...)`.
fn is_lisp_params(builder: &SyntaxBuilder<'_>, node: TsNode<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    if parent.kind() != "list_lit" {
        return false;
    }
    let head = match named_children(parent).into_iter().next() {
        Some(h) => builder.text(h).trim().to_string(),
        None => return false,
    };
    if !LISP_DEF_HEADS.contains(&head.as_str()) {
        return false;
    }
    // Is `node` the first list_lit among the parent's named children?
    named_children(parent)
        .into_iter()
        .find(|c| c.kind() == "list_lit")
        .is_some_and(|first| first.id() == node.id())
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extract a module specifier from an import-ish node: prefer a string
/// literal child, else a dotted identifier path.
fn import_module<'a>(builder: &SyntaxBuilder<'a>, node: TsNode<'_>) -> Option<String> {
    fn find_string<'b>(
        builder: &SyntaxBuilder<'b>,
        node: TsNode<'_>,
        depth: usize,
    ) -> Option<String> {
        if depth > 5 {
            return None;
        }
        let k = node.kind().to_ascii_lowercase();
        if k.contains("string") || k.contains("char") {
            let text = builder.text(node).trim();
            let inner = text
                .trim_matches(|c| c == '"' || c == '\'' || c == '`')
                .trim();
            if !inner.is_empty() && !inner.contains(char::is_whitespace) {
                return Some(inner.to_string());
            }
            return None;
        }
        for child in named_children(node) {
            if let Some(s) = find_string(builder, child, depth + 1) {
                return Some(s);
            }
        }
        None
    }
    if let Some(s) = find_string(builder, node, 0) {
        return Some(s);
    }
    // Dotted/module path: join identifier leaves.
    let mut parts: Vec<&str> = Vec::new();
    collect_identifiers(builder, node, &mut parts, 0);
    // Drop the import keyword itself and bound names.
    let parts: Vec<&str> = parts
        .into_iter()
        .filter(|p| {
            !matches!(
                p.to_ascii_lowercase().as_str(),
                "import"
                    | "require"
                    | "use"
                    | "open"
                    | "include"
                    | "from"
                    | "as"
                    | "load"
                    | "source"
                    | "module"
                    | "package"
                    | "qualified"
                    | "public"
                    | "private"
            )
        })
        .collect();
    if parts.is_empty() {
        return None;
    }
    let module = parts.join(".");
    if module.len() <= 300 && is_plausible_name(&module.replace('.', "x")) {
        Some(module)
    } else {
        None
    }
}

/// Emit a type reference for `*_type`-ish nodes with a plausible name.
fn type_ref_name(builder: &SyntaxBuilder<'_>, node: TsNode<'_>) -> Option<String> {
    let text = builder.text(node).trim();
    // Strip generic arguments: `Map<String, Int>` → `Map`.
    let base = text.split(['<', '[', '(']).next()?.trim();
    if base.len() >= 2
        && is_plausible_name(base)
        && !CALL_KEYWORDS.contains(&base.to_ascii_lowercase().as_str())
    {
        Some(base.to_string())
    } else {
        None
    }
}

/// Heritage names inside a heritage-ish node, with the relation guessed
/// from the node's own text (`implements` → Implements, else Inherits).
fn heritage_names(
    builder: &SyntaxBuilder<'_>,
    node: TsNode<'_>,
) -> Vec<(String, HeritageRelation)> {
    let text = builder.text(node).to_ascii_lowercase();
    let relation = if text.contains("implement") || text.contains("interface") {
        HeritageRelation::Implements
    } else if text.contains("extend") {
        HeritageRelation::Extends
    } else {
        HeritageRelation::Inherits
    };
    let mut names: Vec<String> = Vec::new();
    fn collect<'b>(
        builder: &SyntaxBuilder<'b>,
        node: TsNode<'_>,
        out: &mut Vec<String>,
        depth: usize,
    ) {
        if depth > 5 || out.len() >= 8 {
            return;
        }
        let k = node.kind().to_ascii_lowercase();
        // Skip the clause keywords themselves and nested arg lists.
        if k.contains("argument") || k.contains("parameter") || k.contains("type_arguments") {
            return;
        }
        if k.contains("identifier") || k == "name" || k.ends_with("_name") {
            let t = builder.text(node).trim();
            if is_plausible_name(t) && !is_keyword(t) && !names_contains(out, t) {
                out.push(t.to_string());
            }
            return;
        }
        for child in named_children(node) {
            collect(builder, child, out, depth + 1);
        }
    }
    collect(builder, node, &mut names, 0);
    names.into_iter().map(|n| (n, relation)).collect()
}

fn names_contains(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n == name)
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
    let classified = match kind_override(builder.language, node.kind()) {
        Some(decision) => decision,
        None => classify(node.kind()),
    };
    if let Some(kind) = classified {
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
    extract_edges(builder, node);
    for child in named_children(node) {
        walk(builder, child);
    }
}

/// True when `node` sits in the *head* of a def-macro call
/// (`def f(x), do: body`): grammars like Elixir's parse `def` as an
/// ordinary call whose `arguments` hold both the head `f(x)` and the
/// `do:`/`keywords` body. Head-position calls are declarations, not call
/// sites — body calls are separated by `keywords`/`pair`/`do_block`.
fn in_decl_head(builder: &SyntaxBuilder<'_>, node: TsNode<'_>) -> bool {
    const DEF_HEADS: &[&str] = &[
        "def ",
        "defp ",
        "defmacro ",
        "defmacrop ",
        "defguard ",
        "defguardp ",
        "defdelegate ",
        "defimpl ",
        "defprotocol ",
        "defstruct ",
        "defexception ",
        "defrecord ",
    ];
    let mut cur = node;
    for _ in 0..5 {
        let Some(p) = cur.parent() else { return false };
        let pk = p.kind().to_ascii_lowercase();
        // Body-side containers mean this call is in the `do:` body, not
        // the declaration head.
        if pk.contains("keyword")
            || pk == "pair"
            || pk.contains("do_block")
            || pk == "stab"
            || pk.contains("block")
        {
            return false;
        }
        if pk.contains("argument") {
            // `arguments`' parent must be the def-macro call itself.
            return p
                .parent()
                .map(|gp| {
                    gp.kind().contains("call")
                        && DEF_HEADS
                            .iter()
                            .any(|m| builder.text(gp).trim_start().starts_with(m))
                })
                .unwrap_or(false);
        }
        cur = p;
    }
    false
}

/// Best-effort edge extraction for the generic tier: call sites, import
/// statements, type references and heritage clauses. Everything emitted
/// here is syntax-level — downstream resolution decides status.
fn extract_edges(builder: &mut SyntaxBuilder<'_>, node: TsNode<'_>) {
    let k = node.kind();
    let kl = k.to_ascii_lowercase();

    // Imports / requires / use statements.
    if is_import_kind(&kl) && !kl.contains("declaration") && node.parent().is_some() {
        if let Some(module) = import_module(builder, node) {
            let alias = named_children(node)
                .into_iter()
                .find(|c| {
                    let ck = c.kind().to_ascii_lowercase();
                    ck.contains("alias") || ck.contains("as_name") || ck == "identifier"
                })
                .map(|c| builder.text(c).trim().to_string());
            builder.add_import(ImportData {
                module,
                alias: alias.filter(|a| is_plausible_name(a)),
                items: Vec::new(),
                kind: crate::syntax::ImportKind::Generic,
                range: range(node),
                is_export: false,
            });
        }
    }

    // Call sites — including import-via-call forms (`require "x"`,
    // `import "x"`, `use X.Y`) that grammars model as ordinary calls.
    // Declaration heads (`def run(x)`, `function f(x)`) can surface as
    // call-shaped nodes; skip anything inside a declaration/definition.
    let parent_is_decl = in_decl_head(builder, node)
        || node
            .parent()
            .map(|p| {
                let pk = p.kind().to_ascii_lowercase();
                pk.contains("declaration")
                    || pk.contains("definition")
                    || pk.contains("signature")
                    || pk == "def"
                    || pk == "defp"
                    || pk == "defmacro"
                    || pk == "defmacrop"
            })
            .unwrap_or(false);
    let is_call = !parent_is_decl
        && !in_attribute_context(node)
        && (is_call_kind(&kl) && !kl.contains("declaration") && !kl.contains("definition"))
        || (k == "list_lit" && builder.language == Language::CommonLisp);
    if is_call {
        if let Some((receiver, name, full)) = call_parts(builder, node) {
            const IMPORT_CALLS: &[&str] = &[
                "require",
                "import",
                "use",
                "include",
                "load",
                "source",
                "alias",
                "open",
                "pkg",
                "package",
                "mod",
                "extern",
                "dependency",
            ];
            if receiver.is_none() && IMPORT_CALLS.contains(&name.to_ascii_lowercase().as_str()) {
                // Module specifier is usually the first string literal in
                // the argument list.
                let args = named_children(node)
                    .into_iter()
                    .find(|c| {
                        let ck = c.kind().to_ascii_lowercase();
                        ck.contains("argument") || ck == "arguments" || ck == "params"
                    })
                    .unwrap_or(node);
                if let Some(module) = import_module(builder, args) {
                    builder.add_import(ImportData {
                        module,
                        alias: None,
                        items: Vec::new(),
                        kind: crate::syntax::ImportKind::Generic,
                        range: range(node),
                        is_export: false,
                    });
                    // It IS the import — skip recording a call edge, but
                    // keep the type-ref/heritage checks below harmless.
                    return;
                }
            }
            let kind = if receiver.is_some() {
                CallKind::Method
            } else if name.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                CallKind::Constructor
            } else {
                CallKind::Function
            };
            builder.add_call(receiver, name, full, kind, node);
        }
    }

    // Type references.
    if is_type_ref_kind(&kl) {
        if let Some(name) = type_ref_name(builder, node) {
            builder.add_type_ref(name, node);
        }
    }

    // Heritage clauses.
    if is_heritage_kind(&kl) && !kl.contains("declaration") {
        if let Some(from) = builder.enclosing_type() {
            for (name, relation) in heritage_names(builder, node) {
                builder.add_heritage(from, name, relation, node);
            }
        }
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

    #[test]
    fn generic_adapter_extracts_calls_and_imports() {
        type CallCase<'a> = (
            Language,
            &'a str,
            &'a [(&'a str, Option<&'a str>)],
            &'a [&'a str],
        );
        let cases: &[CallCase] = &[
            (
                Language::Lua,
                "local util = require(\"lib.util\")\nlocal function main()\n  local v = util.double(21)\nend\nmain()\n",
                &[("double", Some("util")), ("main", None)],
                &["lib.util"],
            ),
            (
                Language::Solidity,
                "import \"./lib/util.sol\";\ncontract Token {\n  function transfer() public {}\n}\n",
                &[],
                &["./lib/util.sol"],
            ),
            (
                Language::Elixir,
                "defmodule M do\n  def go do\n    Helper.run(1)\n  end\nend\n",
                &[("run", Some("Helper"))],
                &[],
            ),
            (
                Language::CommonLisp,
                "(defun f (a b) (+ a b) (gcall a b))\n",
                &[("gcall", None)],
                &[],
            ),
        ];
        let mut parser = SyntaxParser::new().unwrap();
        for (lang, src, want_calls, want_imports) in cases {
            let parsed = parser.parse("test", *lang, src).unwrap();
            for (name, receiver) in *want_calls {
                assert!(
                    parsed
                        .calls
                        .iter()
                        .any(|c| c.name == *name && c.receiver.as_deref() == *receiver),
                    "{lang}: missing call {name} recv={receiver:?}; got {:?}",
                    parsed
                        .calls
                        .iter()
                        .map(|c| (&c.name, &c.receiver))
                        .collect::<Vec<_>>()
                );
            }
            for module in *want_imports {
                assert!(
                    parsed.imports.iter().any(|i| i.module == *module),
                    "{lang}: missing import {module}; got {:?}",
                    parsed.imports.iter().map(|i| &i.module).collect::<Vec<_>>()
                );
            }
        }
    }

    /// Per-language kind tables must classify declarations precisely and
    /// suppress name/type-reference noise (verified against real grammar
    /// node kinds — see `kind_override`).
    #[test]
    fn generic_edges_skip_argument_and_attribute_noise() {
        let mut parser = SyntaxParser::new().unwrap();
        // Prisma attribute args (`@default(autoincrement())`, `@relation`)
        // are directive arguments, not calls.
        let prisma = "model User {\n  id Int @id @default(autoincrement())\n  posts Post[]\n}\n";
        let parsed = parser.parse("t.prisma", Language::Prisma, prisma).unwrap();
        assert!(
            parsed.calls.is_empty(),
            "attribute args must not emit calls: {:?}",
            parsed
                .calls
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>()
        );
        // Solidity: `msg.sender` is field access and `call_argument` nodes
        // must not become nested calls; `Transfer(...)`/`SafeMath.add`
        // remain real calls.
        let sol = "contract T {\n  function transfer(address to, uint256 amount) public returns (bool) {\n    balances[msg.sender] -= amount;\n    emit Transfer(msg.sender, to, amount);\n    return true;\n  }\n}\n";
        let parsed = parser.parse("t.sol", Language::Solidity, sol).unwrap();
        let names: Vec<&str> = parsed.calls.iter().map(|c| c.name.as_str()).collect();
        assert!(
            !names.contains(&"sender") && !names.contains(&"amount"),
            "field access/args leaked as calls: {names:?}"
        );
        assert!(
            names
                .iter()
                .all(|n| !matches!(*n, "sender" | "amount" | "to")),
            "field access/args leaked as calls: {names:?}"
        );
        // A plain call expression still emits a call edge.
        let sol2 = "contract T { function f() public { foo(bar); this.baz(1); } }\n";
        let parsed2 = parser.parse("t2.sol", Language::Solidity, sol2).unwrap();
        let names2: Vec<&str> = parsed2.calls.iter().map(|c| c.name.as_str()).collect();
        eprintln!("sol2 calls: {names2:?}");
        assert!(
            names2.contains(&"foo") && names2.contains(&"baz"),
            "real calls missing: {names2:?}"
        );
    }

    #[test]
    fn generic_kind_tables_classify_precisely() {
        type KindCase<'a> = (Language, &'a str, &'a [(&'a str, NodeKind)], &'a [&'a str]);
        let cases: &[KindCase] = &[
            (
                Language::Proto,
                "message User { string name = 1; }\nenum Status { UNKNOWN = 0; }\nservice UserService { rpc GetUser(User) returns (User); }\n",
                &[
                    ("User", NodeKind::Struct),
                    ("Status", NodeKind::Enum),
                    ("UNKNOWN", NodeKind::Constant),
                    ("UserService", NodeKind::Interface),
                    ("GetUser", NodeKind::Function),
                ],
                &[],
            ),
            (
                Language::Prisma,
                "model User { id Int @id name String }\nenum Role { ADMIN USER }\nview ActiveUser { id Int }\n",
                &[
                    ("User", NodeKind::Struct),
                    ("Role", NodeKind::Enum),
                    ("ActiveUser", NodeKind::Struct),
                ],
                &["ADMIN", "USER"], // enum members are not symbols
            ),
            (
                Language::Solidity,
                "library SafeMath { function add(uint a) internal pure returns (uint) { return a; } }\ncontract Token { uint public total; }\n",
                &[
                    ("SafeMath", NodeKind::Module),
                    ("Token", NodeKind::Class),
                    ("add", NodeKind::Function),
                    ("total", NodeKind::Property),
                ],
                &[],
            ),
            (
                Language::Graphql,
                "type Query { user: User }\nunion SearchResult = User | Post\n",
                &[("Query", NodeKind::Class), ("SearchResult", NodeKind::Type)],
                &["Post", "User"], // union members are references, not decls
            ),
            (
                Language::Elixir,
                "defmodule App do\n  def run, do: Util.double(21)\nend\n",
                &[("App", NodeKind::Module), ("run", NodeKind::Function)],
                &["run,"], // no trailing-comma names
            ),
            (
                Language::CommonLisp,
                "(defun add (a b) (+ a b))\n(defvar *g* 1)\n",
                &[("add", NodeKind::Function), ("*g*", NodeKind::Constant)],
                &["add.add"], // defun_header must not duplicate the symbol
            ),
        ];
        let mut parser = SyntaxParser::new().unwrap();
        for (lang, src, want, unwanted) in cases {
            let parsed = parser.parse("test", *lang, src).unwrap();
            let names: Vec<(&str, NodeKind)> = parsed
                .symbols
                .iter()
                .map(|s| (s.name.as_str(), s.kind))
                .collect();
            for (name, kind) in *want {
                assert!(
                    names.contains(&(*name, *kind)),
                    "{lang}: missing {kind:?} {name}; got {names:?}"
                );
            }
            for name in *unwanted {
                assert!(
                    !names
                        .iter()
                        .any(|(n, _)| n == name || n.starts_with(&format!("{name}."))),
                    "{lang}: unexpected symbol {name}; got {names:?}"
                );
            }
        }
    }
}
