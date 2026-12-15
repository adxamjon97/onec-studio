//! TernaryOperatorUsage: any `?(...)` (off by default).
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "TernaryOperatorUsage", kind: "CODE_SMELL", severity: "MINOR", default_on: false, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["ternary_expression"]).into_iter().map(|n| r.node(m, n, "Используйте конструкцию Если-Иначе вместо тернарного оператора")).collect()
}
