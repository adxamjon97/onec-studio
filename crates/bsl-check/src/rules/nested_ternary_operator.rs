//! NestedTernaryOperator: `?(...)` inside another `?(...)` or more than one in the condition of Если.
use super::{if_condition_complexity::conditions, Rule};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "NestedTernaryOperator", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
const MSG: &str = "Не рекомендуется использовать вложенный тернарный оператор";

fn ternaries<'a>(n: Node<'a>, out: &mut Vec<Node<'a>>) {
    if n.kind() == "ternary_expression" {
        out.push(n)
    }
    let mut c = n.walk();
    for k in n.children(&mut c) {
        ternaries(k, out)
    }
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut mark = |root: Node, skip: usize| {
        let mut v = Vec::new();
        ternaries(root, &mut v);
        for t in v.into_iter().skip(skip) {
            out.push(r.node(m, t, MSG));
        }
    };
    for c in conditions(m) {
        mark(c, 0);
    }
    for t in m.of_kind(&["ternary_expression"]) {
        mark(t, 1);
    }
    out
}
