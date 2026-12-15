use tree_sitter::Node as TsNode;

use tracers_core::NodeKind;

use crate::syntax::{CallKind, LocalBinding};
use crate::util::{
    SyntaxBuilder, child_field, first_named, is_builtin_type, is_upper_camel, named_children, range,
};

use super::items::parse_item;

pub(crate) fn parse_call(builder: &mut SyntaxBuilder<'_>, node: TsNode<'_>) {
    let Some(function) = child_field(node, "function") else {
        return;
    };
    match function.kind() {
        "identifier" => {
            let name = builder.text(function).to_string();
            if !is_builtin_type(&name) {
                builder.add_call(None, name.clone(), name, CallKind::Function, node);
            }
        }
        "scoped_identifier" => {
            let full = builder.text(function).to_string();
            let path = child_field(function, "path")
                .map(|path| builder.text(path).to_string())
                .unwrap_or_default();
            let name = child_field(function, "name")
                .map(|name| builder.text(name).to_string())
                .unwrap_or_else(|| full.rsplit("::").next().unwrap_or(&full).to_string());
            let kind = if is_upper_camel(path.rsplit("::").next().unwrap_or(&path)) {
                CallKind::Constructor
            } else {
                CallKind::Function
            };
            builder.add_call(Some(path), name, full, kind, node);
        }
        "field_expression" => {
            let full = builder.text(function).to_string();
            let receiver = child_field(function, "value").map(|value| {
                chained_receiver(builder, value).unwrap_or_else(|| builder.text(value).to_string())
            });
            let name = child_field(function, "field")
                .map(|field| builder.text(field).to_string())
                .unwrap_or_else(|| full.rsplit('.').next().unwrap_or(&full).to_string());
            builder.add_call(receiver, name, full, CallKind::Method, node);
        }
        "generic_function" => {
            if let Some(inner) = child_field(function, "function") {
                let full = builder.text(inner).to_string();
                if inner.kind() == "field_expression" {
                    let receiver = child_field(inner, "value").map(|v| builder.text(v).to_string());
                    if let Some(field) = child_field(inner, "field") {
                        let name = builder.text(field).to_string();
                        builder.add_call(receiver, name, full, CallKind::Method, node);
                    }
                } else if let Some(leaf) = callee_leaf(inner) {
                    let name = builder.text(leaf).to_string();
                    builder.add_call(None, name, full, CallKind::Function, node);
                }
            }
        }
        _ => {
            let full = builder.text(function).to_string();
            if let Some(leaf) = callee_leaf(function) {
                let name = builder.text(leaf).to_string();
                builder.add_call(None, name, full, CallKind::Function, node);
            }
        }
    }
}

/// For `f().g()` chains, express the receiver as a type sentinel so
/// analysis can recover it from the inner callee's declared result type
/// (`Node::new(..).with_language(..)` → receiver type `Node`).
/// `@call:{callee}:0` covers plain/path calls; `@meth|{recv}|{name}`
/// covers method calls whose receiver is itself expressible. Returns
/// `None` for receivers that are not simple calls.
fn chained_receiver(builder: &SyntaxBuilder<'_>, node: TsNode<'_>) -> Option<String> {
    let mut inner = node;
    while matches!(
        inner.kind(),
        "try_expression" | "await_expression" | "parenthesized_expression"
    ) {
        inner = first_named(inner)?;
    }
    (inner.kind() == "call_expression")
        .then(|| child_field(inner, "function"))
        .flatten()
        .and_then(|function| function_sentinel(builder, function))
}

fn function_sentinel(builder: &SyntaxBuilder<'_>, function: TsNode<'_>) -> Option<String> {
    match function.kind() {
        "identifier" | "scoped_identifier" => {
            let callee = builder.text(function);
            (!callee.is_empty()).then(|| format!("@call:{callee}:0"))
        }
        "generic_function" => {
            child_field(function, "function").and_then(|inner| function_sentinel(builder, inner))
        }
        "field_expression" => {
            let value = child_field(function, "value")?;
            let field = child_field(function, "field")?;
            let recv = value_sentinel(builder, value)?;
            let name = builder.text(field);
            (!name.is_empty()).then(|| format!("@meth|{recv}|{name}"))
        }
        _ => None,
    }
}

/// Receiver expression inside a method call: a nested call sentinel, or a
/// bare local/self name the analysis can type.
fn value_sentinel(builder: &SyntaxBuilder<'_>, node: TsNode<'_>) -> Option<String> {
    let mut inner = node;
    while matches!(
        inner.kind(),
        "try_expression" | "await_expression" | "parenthesized_expression"
    ) {
        inner = first_named(inner)?;
    }
    match inner.kind() {
        "call_expression" => {
            child_field(inner, "function").and_then(|function| function_sentinel(builder, function))
        }
        "identifier" => {
            let name = builder.text(inner);
            (!name.is_empty()).then(|| name.to_string())
        }
        _ => None,
    }
}

/// Walk a callee expression down to its terminal identifier node.
///
/// Chained calls (`a.b().c()`), generic arguments, and wrappers
/// (`await`, `?`, parentheses) otherwise leak whole expression text into
/// the call name.
fn callee_leaf<'a>(node: TsNode<'a>) -> Option<TsNode<'a>> {
    match node.kind() {
        "identifier" | "field_identifier" | "type_identifier" => Some(node),
        "field_expression" => child_field(node, "field"),
        "scoped_identifier" => child_field(node, "name"),
        "generic_function" | "call_expression" => {
            child_field(node, "function").and_then(|inner| callee_leaf(inner))
        }
        "await_expression"
        | "try_expression"
        | "reference_expression"
        | "parenthesized_expression"
        | "index_expression"
        | "subscript_expression"
        | "cast_expression"
        | "borrow_expression"
        | "deref_expression" => first_named(node).and_then(|inner| callee_leaf(inner)),
        _ => named_children(node)
            .last()
            .and_then(|child| callee_leaf(*child)),
    }
}

pub(crate) fn parse_struct_expression(builder: &mut SyntaxBuilder<'_>, node: TsNode<'_>) {
    if let Some(name_node) = child_field(node, "name") {
        let name = super::types::rust_type_name(builder, name_node);
        if !name.is_empty() {
            builder.add_call(None, name.clone(), name, CallKind::Constructor, node);
        }
        collect_type_refs(builder, name_node);
    }
}

pub(crate) fn parse_let(builder: &mut SyntaxBuilder<'_>, node: TsNode<'_>) {
    let Some(pattern) = child_field(node, "pattern") else {
        if let Some(value) = child_field(node, "value") {
            parse_item(builder, value, false);
        }
        return;
    };
    let value = child_field(node, "value");
    let type_node = child_field(node, "type");
    if pattern.kind() == "identifier" {
        let name = builder.text(pattern).to_string();
        builder.add_symbol(NodeKind::Variable, name.clone(), node, None, false);
        let mut inferred =
            type_node.map(|type_node| super::types::rust_type_name(builder, type_node));
        if inferred.as_deref().unwrap_or("").is_empty() {
            inferred = value.and_then(|value| infer_expression_type(builder, value));
        }
        if let Some(type_name) = inferred.filter(|name| !name.is_empty()) {
            builder.locals.push(LocalBinding {
                scope: builder.caller(),
                name,
                type_name,
                range: range(node),
            });
        }
    }
    if let Some(type_node) = type_node {
        collect_type_refs(builder, type_node);
    }
    if let Some(value) = value {
        parse_item(builder, value, false);
    }
}

pub(crate) fn infer_expression_type(
    builder: &SyntaxBuilder<'_>,
    node: TsNode<'_>,
) -> Option<String> {
    match node.kind() {
        "struct_expression" => {
            child_field(node, "name").map(|name| super::types::rust_type_name(builder, name))
        }
        "call_expression" => {
            let function = child_field(node, "function")?;
            if function.kind() == "scoped_identifier" {
                let path = child_field(function, "path")?;
                let candidate = super::types::rust_type_name(builder, path);
                let last = candidate.rsplit("::").next().unwrap_or(&candidate);
                if is_upper_camel(last) {
                    return Some(candidate);
                }
                // `Move::new(..)`, `Position::standard()`: the type is the
                // path minus its lowercase associated-function segment.
                let segments: Vec<&str> = candidate.split("::").collect();
                if segments.len() >= 2 && is_upper_camel(segments[segments.len() - 2]) {
                    return Some(segments[..segments.len() - 1].join("::"));
                }
            }
            // `let x = value.clone()` keeps the receiver's type when the
            // receiver is a known local (`position: &Position`).
            if function.kind() == "field_expression" {
                let is_clone = child_field(function, "field")
                    .is_some_and(|field| builder.text(field) == "clone");
                if is_clone {
                    if let Some(value) = child_field(function, "value") {
                        let receiver = builder.text(value).to_string();
                        if receiver.chars().all(|c| c.is_alphanumeric() || c == '_') {
                            let caller = builder.caller();
                            if let Some(binding) =
                                builder.locals.iter().rev().find(|binding| {
                                    binding.name == receiver && binding.scope == caller
                                })
                            {
                                return Some(binding.type_name.clone());
                            }
                        }
                    }
                }
            }
            // `let x = recv.method()`: same deferral through `@meth` —
            // the method's result type supplies the binding's type.
            if function.kind() == "field_expression" {
                if let (Some(value), Some(field)) = (
                    child_field(function, "value"),
                    child_field(function, "field"),
                ) {
                    if let Some(recv) = value_sentinel(builder, value) {
                        let name = builder.text(field);
                        if !name.is_empty() {
                            return Some(format!("@meth|{recv}|{name}"));
                        }
                    }
                }
            }
            // `let x = f()` / `let x = module::f()`: defer to analysis via
            // the `@call:` sentinel — the callee's `-> Type` signature
            // supplies the binding's type.
            match function.kind() {
                "identifier" => {
                    let name = builder.text(function);
                    if !is_builtin_type(name) {
                        return Some(format!("@call:{name}:0"));
                    }
                }
                "scoped_identifier" => {
                    let full = builder.text(function);
                    if full.contains("::") {
                        return Some(format!("@call:{full}:0"));
                    }
                }
                _ => {}
            }
            None
        }
        // `let x = a.b` / `let x = self.a.b`: record the field path; the
        // analysis resolves each hop through declared field types.
        "field_expression" => {
            let value = child_field(node, "value")?;
            let field = child_field(node, "field")?;
            let base = builder.text(value).to_string();
            if base.contains(['(', ' ', '\n']) {
                return None;
            }
            Some(format!("{base}.{}", builder.text(field)))
        }
        "reference_expression"
        | "parenthesized_expression"
        | "await_expression"
        | "try_expression" => {
            first_named(node).and_then(|inner| infer_expression_type(builder, inner))
        }
        _ => None,
    }
}

pub(crate) fn collect_type_refs(builder: &mut SyntaxBuilder<'_>, node: TsNode<'_>) {
    match node.kind() {
        // `[T; N]`: the length is a const expression (`N`, `L1 * 2`), not a
        // type — only the element type produces type references.
        "array_type" => {
            if let Some(element) = child_field(node, "element") {
                collect_type_refs(builder, element);
            }
        }
        // `const N: usize = L1` inside generic lists: `name`/`value` are a
        // declaration and a const expression; only `type` is a type use.
        "const_parameter" => {
            if let Some(type_node) = child_field(node, "type") {
                collect_type_refs(builder, type_node);
            }
        }
        "type_identifier" | "identifier" => {
            let name = builder.text(node).to_string();
            if !is_builtin_type(&name) && is_upper_camel(&name) {
                builder.add_type_ref(name, node);
            }
        }
        "scoped_type_identifier" => {
            // Keep the full path (`serde_json::Value`, `crate::position::Piece`);
            // resolution tries the qualified path first and falls back to
            // the last segment for import-bound names.
            let text = builder.text(node).to_string();
            let last = text.rsplit("::").next().unwrap_or(&text);
            if !is_builtin_type(last) {
                builder.add_type_ref(text, node);
            }
        }
        _ => {
            for child in named_children(node) {
                collect_type_refs(builder, child);
            }
        }
    }
}
