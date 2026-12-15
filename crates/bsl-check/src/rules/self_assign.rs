//! SelfAssign: `А = А`.
use super::Rule;
use crate::module::tokens;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "SelfAssign", kind: "ERROR", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["assignment_statement"])
        .into_iter()
        .filter(|a| {
            let (Some(l), Some(rv)) = (a.child_by_field_name("left"), a.child_by_field_name("right")) else { return false };
            let (lt, rt) = (tokens(l), tokens(rv));
            lt.len() == rt.len() && lt.iter().zip(&rt).all(|(x, y)| m.src(*x).to_lowercase() == m.src(*y).to_lowercase())
        })
        .map(|a| r.node(m, a, "Удалите бесполезное присваивание переменной самой себе"))
        .collect()
}
