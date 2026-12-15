use tree_sitter::Node as TsNode;

use tracers_core::{NodeKind, Visibility};

use crate::util::{SyntaxBuilder, child_field, named_children};

use super::calls::collect_type_refs;
use super::types::rust_visibility;

pub(crate) fn parse_function(
    builder: &mut SyntaxBuilder<'_>,
    node: TsNode<'_>,
    exported: bool,
    kind: NodeKind,
) {
    let Some(name_node) = child_field(node, "name") else {
        return;
    };
    let name = builder.text(name_node).to_string();
    let visibility = rust_visibility(builder, node);
    let id = builder.add_symbol(
        kind,
        name,
        node,
        visibility,
        exported || visibility == Some(Visibility::Public),
    );
    builder.push(id);
    builder.push_generics(node);
    collect_function_signature(builder, node);
    if let Some(body) = child_field(node, "body") {
        super::items::parse_item(builder, body, false);
    }
    builder.pop_generics();
    builder.pop();
}

pub(crate) fn collect_function_signature(builder: &mut SyntaxBuilder<'_>, node: TsNode<'_>) {
    if let Some(parameters) = child_field(node, "parameters") {
        for parameter in named_children(parameters) {
            if let Some(type_node) = child_field(parameter, "type") {
                collect_type_refs(builder, type_node);
                // Record `name: Type` so receiver calls like
                // `position.get_piece()` can resolve through the param type.
                if let Some(pattern) = child_field(parameter, "pattern") {
                    if pattern.kind() == "identifier" {
                        let type_name = super::types::rust_type_name(builder, type_node);
                        builder.add_local(builder.text(pattern).to_string(), type_name, parameter);
                    }
                }
            }
        }
    }
    if let Some(return_type) = child_field(node, "return_type") {
        collect_type_refs(builder, return_type);
        // `signature()` keeps only the first line, so multi-line headers
        // lose their `-> Type`. Re-attach it for the analysis-side
        // `@call:` result-type expansion.
        let caller = builder.caller();
        let ret = builder.text(return_type).trim().to_string();
        if let Some(symbol) = builder
            .symbols
            .iter_mut()
            .find(|symbol| Some(symbol.local_id) == caller)
        {
            if let Some(signature) = symbol.signature.as_mut() {
                if !signature.ends_with("...") {
                    signature.push(' ');
                    signature.push_str(&ret);
                }
            }
        }
    }
    if let Some(type_parameters) = child_field(node, "type_parameters") {
        for parameter in named_children(type_parameters) {
            // Bounds (`T: Trait`) and defaults (`T = Foo`) are real type
            // uses; the parameter name itself is a declaration.
            for field in ["bounds", "default_type", "type"] {
                if let Some(type_node) = child_field(parameter, field) {
                    collect_type_refs(builder, type_node);
                }
            }
        }
    }
}
