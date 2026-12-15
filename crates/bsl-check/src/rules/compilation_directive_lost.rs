//! CompilationDirectiveLost: a form or command module method without `&НаКлиенте`/`&НаСервере`...
//! Ordinary (not managed) forms have no directives: a form next to its `Form.bin` is skipped.
use super::{module_type, ordinary_form, ModuleType, Rule};
use crate::module::is_directive;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "CompilationDirectiveLost", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    if module_type(&m.path) == ModuleType::Form && ordinary_form(&m.path) {
        return vec![];
    }
    m.methods()
        .into_iter()
        .filter(|f| !f.annotations().iter().any(|a| is_directive(m, *a)))
        .map(|f| r.node(m, f.name(), format!("Укажите директиву компиляции у метода \"{}\"", m.src(f.name()))))
        .collect()
}
