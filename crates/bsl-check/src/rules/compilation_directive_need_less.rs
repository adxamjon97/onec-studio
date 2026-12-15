//! CompilationDirectiveNeedLess: `&НаСервере` and the like in modules that run only on the server.
use super::Rule;
use crate::module::is_directive;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "CompilationDirectiveNeedLess", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["annotation"]).into_iter().filter(|a| is_directive(m, *a)).map(|a| r.node(m, a, "Удалите директиву компиляции")).collect()
}
