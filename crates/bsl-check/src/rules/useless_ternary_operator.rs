//! UselessTernaryOperator: `?(Истина, ...)`, `?(А, Истина, Ложь)` and the like.
use super::Rule;
use crate::module::named;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "UselessTernaryOperator", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

/// Is an expression just `Истина` or `Ложь`: Some(true/false).
pub fn bool_const(n: Node) -> Option<bool> {
    let mut n = n;
    while n.kind() == "expression" || n.kind() == "const_expression" || n.kind() == "boolean" {
        let k = named(n);
        if n.kind() == "boolean" {
            return Some(n.child(0)?.kind() == "TRUE_KEYWORD");
        }
        if k.len() != 1 {
            return None;
        }
        n = k[0];
    }
    None
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for t in m.of_kind(&["ternary_expression"]) {
        let (Some(c), Some(a), Some(b)) = (t.child_by_field_name("condition"), t.child_by_field_name("consequence"), t.child_by_field_name("alternative")) else { continue };
        if bool_const(c).is_some() || (bool_const(a).is_some() && bool_const(b).is_some()) {
            out.push(r.node(m, t, "Бесполезный тернарный оператор"));
        }
    }
    out
}
