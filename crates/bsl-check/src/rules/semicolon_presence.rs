//! SemicolonPresence: a statement without `;` at its end.
use super::Rule;
use crate::module::is_statement;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "SemicolonPresence", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    m.walk(|n| {
        let k = n.kind();
        if !is_statement(k) || matches!(k, "var_definition" | "label_statement" | "empty_statement") || n.has_error() {
            return;
        }
        if n.next_sibling().is_some_and(|s| s.kind() == ";") {
            return;
        }
        let last = crate::module::tokens(n).last().copied().unwrap_or(n);
        out.push(r.node(m, last, "Пропущена точка с запятой в конце выражения"));
    });
    out
}
