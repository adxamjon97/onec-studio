//! EmptyStatement: a lone `;`.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "EmptyStatement", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["empty_statement"])
        .into_iter()
        // `Перем А;` - the grammar leaves its `;` as an empty statement.
        .filter(|n| n.prev_sibling().map_or(true, |p| p.kind() != "var_definition" && !p.is_error() && !p.has_error()))
        .map(|n| r.node(m, n, "Удалите \";\""))
        .collect()
}
