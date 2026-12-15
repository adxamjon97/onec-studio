//! FunctionShouldHaveReturn: a function with no `Возврат`.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "FunctionShouldHaveReturn", kind: "ERROR", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        if !f.is_function() || f.0.has_error() || f.end().kind() != "ENDFUNCTION_KEYWORD" {
            continue;
        }
        let mut has = false;
        crate::module::leaves(f.0, &mut |l| has |= l.kind() == "RETURN_KEYWORD");
        if !has {
            out.push(r.node(m, f.name(), "Функция не содержит \"Возврат\""));
        }
    }
    out
}
