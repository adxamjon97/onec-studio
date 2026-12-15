//! FunctionNameStartsWithGet: a function named `Получить...`.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "FunctionNameStartsWithGet", kind: "CODE_SMELL", severity: "INFO", default_on: false, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.methods()
        .into_iter()
        .filter(|f| f.is_function() && m.src(f.name()).to_lowercase().starts_with("получить"))
        .map(|f| r.node(m, f.name(), "Уберите слово \"Получить\" из имени функции"))
        .collect()
}
