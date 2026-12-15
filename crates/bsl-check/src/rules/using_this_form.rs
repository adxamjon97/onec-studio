//! UsingThisForm: the old `ЭтаФорма` instead of `ЭтотОбъект` in form modules.
use super::Rule;
use crate::module::{is_name};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UsingThisForm", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

const NAMES: &[&str] = &["ЭтаФорма", "ThisForm"];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["identifier"]) {
        if !is_name(m.src(n), NAMES) {
            continue;
        }
        let p = n.parent();
        // A call `ЭтаФорма()` or `Модуль.ЭтаФорма()`, or a parameter declaration.
        if p.is_some_and(|p| (p.kind() == "method_call" && p.child_by_field_name("name") == Some(n)) || p.kind() == "parameter") {
            continue;
        }
        // A method that takes a `ЭтаФорма` parameter means its own variable.
        let shadowed = m.method_of(n).is_some_and(|f| {
            f.params().iter().any(|p| {
                let name = p.child_by_field_name("name").unwrap_or(*p);
                let s = m.src(name).to_lowercase();
                s.starts_with("этаформа") || s.starts_with("thisform")
            })
        });
        if !shadowed {
            out.push(r.node(m, n, "Вместо устаревшего свойства \"ЭтаФорма\" следует использовать \"ЭтотОбъект\""));
        }
    }
    out
}
