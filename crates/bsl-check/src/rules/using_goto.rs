//! UsingGoto: `Перейти ~Метка`.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UsingGoto", kind: "CODE_SMELL", severity: "CRITICAL", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["goto_statement"]).into_iter().map(|s| r.at(m, m.range(s), "Оператор \"Перейти\" не должен использоваться")).collect()
}
