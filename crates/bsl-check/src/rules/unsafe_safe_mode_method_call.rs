//! UnsafeSafeModeMethodCall: `Если БезопасныйРежим() Тогда` - since 8.3.1 it returns a string, not a boolean.
use super::{find_method::named_calls, Rule};
use crate::module::{is_name, kids};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "UnsafeSafeModeMethodCall", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

fn op(m: &Module, b: Node) -> String {
    b.child_by_field_name("operator").map(|o| m.src(o).to_lowercase()).unwrap_or_default()
}

fn is_bool_op(s: &str) -> bool {
    is_name(s, &["И", "ИЛИ", "AND", "OR"])
}

fn unsafe_use(m: &Module, call: Node) -> bool {
    // Climb wrapping `expression` / parentheses to the operand node.
    let mut n = call;
    while let Some(p) = n.parent() {
        match p.kind() {
            "expression" | "parenthesized_expression" => n = p,
            "unary_expression" => return true,
            "binary_expression" => {
                let o = op(m, p);
                if is_bool_op(&o) {
                    // A bool operand: unsafe unless the other side compares.
                    return true;
                }
                return false;
            }
            "if_statement" | "elseif_clause" => return kids(p).iter().any(|k| k.id() == n.id()),
            _ => return false,
        }
    }
    false
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    named_calls(m, &["БезопасныйРежим", "SafeMode"])
        .into_iter()
        .filter(|(n, g)| *g && unsafe_use(m, n.parent().unwrap()))
        .map(|(n, _)| r.node(m, n, "Используйте явное сравнение с Булево при вызове БезопасныйРежим()"))
        .collect()
}
