//! SeveralCompilerDirectives: two or more compiler directives on a method or a module variable.
use super::Rule;
use crate::module::{annotations_before, is_directive, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "SeveralCompilerDirectives", kind: "ERROR", severity: "CRITICAL", default_on: true, check };
const MSG: &str = "Указано несколько директив компиляции";

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        if f.annotations().iter().filter(|a| is_directive(m, **a)).count() > 1 {
            out.push(r.node(m, f.name(), MSG));
        }
    }
    for v in m.of_kind(&["var_definition"]) {
        if m.method_of(v).is_some() {
            continue;
        }
        if annotations_before(v).iter().filter(|a| is_directive(m, **a)).count() > 1 {
            let specs: Vec<_> = kids(v).into_iter().filter(|k| k.kind() == "variable_spec").collect();
            if let (Some(a), Some(b)) = (specs.first(), specs.last()) {
                out.push(r.at(m, m.span(*a, *b), MSG));
            }
        }
    }
    out
}
