//! ParseError: the module does not parse; 1C will not compile it.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ParseError", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    if !m.tree.root_node().has_error() {
        return vec![];
    }
    m.nodes()
        .into_iter()
        .filter(|n| n.is_error() || n.is_missing())
        .map(|n| {
            r.node(
                m,
                n,
                if n.is_missing() {
                    format!("Ошибка разбора: ожидается {}", n.kind())
                } else {
                    let t: String = m.src(n).chars().take(30).collect();
                    format!("Ошибка разбора: неожиданное «{}»", t.trim())
                },
            )
        })
        .collect()
}
