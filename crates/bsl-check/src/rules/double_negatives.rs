//! DoubleNegatives: `НЕ НЕ А`, `НЕ А <> Б`.
use super::Rule;
use crate::module::{is_name, tokens};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "DoubleNegatives", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn is_not(m: &Module, n: Node) -> bool {
    n.kind() == "unary_expression" && n.child_by_field_name("operator").is_some_and(|o| is_name(m.src(o), &["НЕ", "NOT"]))
}

/// The expression under `n`, through `expression` and parentheses.
fn inner(n: Node) -> Node {
    let mut n = n;
    while matches!(n.kind(), "expression" | "parenthesized_expression") && n.named_child_count() == 1 {
        n = n.named_child(0).unwrap();
    }
    n
}

/// The leftmost operand of a comparison, through arithmetic without parentheses:
/// `НЕ А + 1 <> Б` is `НЕ ((А + 1) <> Б)` in 1C, but the tree binds `НЕ` to `А`.
fn leading_not<'a>(m: &Module, n: Node<'a>) -> Option<Node<'a>> {
    let mut n = n;
    loop {
        match n.kind() {
            "expression" if n.named_child_count() == 1 => n = n.named_child(0)?,
            "binary_expression" => {
                let op = m.src(n.child_by_field_name("operator")?);
                if !matches!(op, "+" | "-" | "*" | "/" | "%") {
                    return None;
                }
                n = n.child_by_field_name("left")?;
            }
            "unary_expression" if is_not(m, n) => return Some(n),
            _ => return None,
        }
    }
}

fn last(n: Node) -> Option<Node> {
    tokens(n).last().copied()
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    const MSG: &str = "Использование двойных отрицаний усложняет понимание кода";
    let mut out = Vec::new();
    for n in m.of_kind(&["unary_expression", "binary_expression"]) {
        if n.kind() == "unary_expression" {
            if !is_not(m, n) {
                continue;
            }
            let Some(arg) = n.child_by_field_name("argument") else { continue };
            let a = inner(arg);
            let end = if is_not(m, a) {
                a.child_by_field_name("argument").and_then(last)
            } else if a.kind() == "binary_expression" && a.child_by_field_name("operator").is_some_and(|o| m.src(o) == "<>") {
                a.child_by_field_name("right").and_then(last)
            } else {
                None
            };
            if let Some(e) = end {
                out.push(r.at(m, m.span(tokens(n)[0], e), MSG));
            }
        } else if n.child_by_field_name("operator").is_some_and(|o| m.src(o) == "<>") {
            let (Some(l), Some(rt)) = (n.child_by_field_name("left"), n.child_by_field_name("right")) else { continue };
            if let (Some(not), Some(e)) = (leading_not(m, l), last(rt)) {
                out.push(r.at(m, m.span(tokens(not)[0], e), MSG));
            }
        }
    }
    out
}
