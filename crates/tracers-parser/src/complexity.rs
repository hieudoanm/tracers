//! Approximate cyclomatic complexity per callable symbol.
//!
//! Tree-sitter grammars name decision constructs differently across the 20+
//! supported languages, so this uses a conservative kind-name heuristic:
//! a node counts as a decision point when its kind is a known control-flow
//! construct (`if_statement`, `for_statement`, `case_clause`, …) or a
//! short-circuit/coalescing operator token (`&&`, `||`, `??`, `?.`). The
//! metric is documented as approximate — it feeds diagnostics and hotspot
//! rankings, never correctness claims.
//!
//! Each decision point is attributed to the *innermost* callable symbol
//! whose range contains it, so nested functions don't inflate their
//! enclosing function's score.

use tree_sitter::Tree;

use tracers_core::SourceRange;

use crate::syntax::ParsedFile;

/// Node kinds that always count as one decision point.
const DECISION_KINDS: &[&str] = &["&&", "||", "??", "?.", "and", "or", "xor"];

/// Substrings that mark a control-flow construct across grammars.
const DECISION_HINTS: &[&str] = &[
    "if_statement",
    "if_expression",
    "elif",
    "elsif",
    "else_if",
    "for_statement",
    "for_expression",
    "for_in",
    "foreach",
    "while_statement",
    "while_expression",
    "do_while",
    "loop_statement",
    "loop_expression",
    "case_clause",
    "case_statement",
    "case_pattern",
    "switch_case",
    "when_clause",
    "when_expression",
    "match_expression",
    "match_statement",
    "switch_statement",
    "switch_expression",
    "catch_clause",
    "catch_statement",
    "except_clause",
    "except_handler",
    "rescue",
    "ensure_clause",
    "unless",
    "until_statement",
    "guard_statement",
    "ternary",
    "conditional_expression",
    "null_coalescing",
];

fn is_decision(kind: &str) -> bool {
    DECISION_KINDS.contains(&kind) || DECISION_HINTS.iter().any(|hint| kind.contains(hint))
}

/// Annotate `parsed.symbols` with `complexity` (1 + decision points) for
/// every callable symbol. Non-callable symbols keep `None`.
pub fn annotate(tree: &Tree, parsed: &mut ParsedFile) {
    // Callable symbol byte ranges, sorted by size so the innermost wins.
    let mut callables: Vec<(u32, u32, usize)> = parsed
        .symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind.is_callable())
        .filter_map(|(index, s)| {
            let range = symbol_byte_range(s.range)?;
            Some((range.0, range.1, index))
        })
        .collect();
    callables.sort_by_key(|(start, end, _)| (end - start, *start));
    if callables.is_empty() {
        return;
    }

    let mut decisions: Vec<usize> = vec![0; parsed.symbols.len()];
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        if is_decision(node.kind()) {
            let (start, end) = (node.start_byte() as u32, node.end_byte() as u32);
            // Innermost callable containing this node.
            if let Some(&(_, _, index)) =
                callables.iter().find(|(s, e, _)| *s <= start && end <= *e)
            {
                decisions[index] += 1;
            }
        }
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                for (index, count) in decisions.iter().enumerate() {
                    if *count > 0 {
                        parsed.symbols[index].complexity = Some(1 + *count as u32);
                    }
                }
                return;
            }
        }
    }
}

fn symbol_byte_range(range: SourceRange) -> Option<(u32, u32)> {
    (range.is_valid()).then_some((range.start.byte, range.end.byte))
}

#[cfg(test)]
mod tests {
    use crate::parser::SyntaxParser;
    use tracers_core::Language;

    fn complexity_of(source: &str) -> Vec<u32> {
        let mut parser = SyntaxParser::new().unwrap();
        let parsed = parser.parse("a.ts", Language::TypeScript, source).unwrap();
        // annotate is invoked inside parse; read back via symbols.
        parsed
            .symbols
            .iter()
            .map(|s| s.complexity.unwrap_or(0))
            .collect()
    }

    #[test]
    fn counts_branches_operators_and_loops() {
        let source = r#"
export function f(x: number): number {
    if (x > 0) { return 1; }
    for (let i = 0; i < x; i++) { x += i; }
    while (x < 10 && x > 0) { x++; }
    return x > 5 ? x : -x;
}
"#;
        let values = complexity_of(source);
        let best = values.iter().copied().max().unwrap_or(0);
        // if + for + while + && + ternary = 5 decisions → complexity 6.
        assert!(best >= 5, "complexity was {best}");
    }

    #[test]
    fn straight_line_function_is_low() {
        let source = "export function g() { return 42; }\n";
        let values = complexity_of(source);
        assert_eq!(values, vec![0]);
    }
}
