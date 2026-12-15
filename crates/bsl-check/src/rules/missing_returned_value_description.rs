//! MissingReturnedValueDescription: a function description without `Возвращаемое значение:`,
//! or a procedure description with one.
use super::doc::method_doc;
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "MissingReturnedValueDescription", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        let Some(doc) = method_doc(m, &f) else { continue };
        if !f.is_function() {
            if !doc.returns.is_empty() {
                out.push(r.node(m, f.name(), "Удалите описание возвращаемого значения для процедуры"));
            }
        } else if doc.returns.is_empty() && !doc.links {
            out.push(r.node(m, f.name(), "Добавьте описание возвращаемого значения функции"));
        }
    }
    out
}
