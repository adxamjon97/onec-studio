//! UnaryPlusInConcatenation: `"а" + + Б` - a unary plus right after a binary one.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UnaryPlusInConcatenation", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut prev: Option<tree_sitter::Node> = None;
    let mut toks = Vec::new();
    crate::module::leaves(m.tree.root_node(), &mut |l| {
        if l.kind() != "line_comment" {
            toks.push(l)
        }
    });
    for (i, t) in toks.iter().enumerate() {
        let is_plus = m.src(*t) == "+";
        if is_plus && prev.is_some_and(|p| m.src(p) == "+") {
            // Not before a number.
            let next_num = toks.get(i + 1).is_some_and(|n| n.kind() == "number");
            if !next_num {
                out.push(r.node(m, *t, "Унарный плюс в конкатенации строк потенциально приводит к ошибке времени выполнения"));
            }
        }
        prev = Some(*t);
    }
    out
}
