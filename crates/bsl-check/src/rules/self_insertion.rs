//! SelfInsertion: `Коллекция.Добавить(Коллекция)`.
use super::Rule;
use crate::module::{is_name, kids, named};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "SelfInsertion", kind: "ERROR", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for s in m.of_kind(&["call_statement"]) {
        let Some(ce) = named(s).into_iter().find(|k| k.kind() == "call_expression") else { continue };
        let ks = kids(ce);
        let Some(call) = ks.last().filter(|k| k.kind() == "method_call") else { continue };
        let Some(name) = call.child_by_field_name("name") else { continue };
        if !is_name(m.src(name), &["Вставить", "Добавить", "Insert", "Add"]) {
            continue;
        }
        // The root identifier of the call chain.
        let mut root = ks[0];
        while root.kind() == "access" {
            match kids(root).first() {
                Some(k) => root = *k,
                None => break,
            }
        }
        if root.kind() != "identifier" {
            continue;
        }
        let id = m.src(root).trim();
        let Some(args) = call.child_by_field_name("arguments") else { continue };
        for a in named(args) {
            if m.src(a).trim() == id {
                out.push(r.node(m, s, "Удалите вставку коллекции в саму себя"));
            }
        }
    }
    out
}
