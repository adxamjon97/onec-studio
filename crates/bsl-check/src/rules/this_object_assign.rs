//! ThisObjectAssign: `ЭтотОбъект = ...` - the property is read-only.
use super::Rule;
use crate::module::is_name;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ThisObjectAssign", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["assignment_statement"])
        .into_iter()
        .filter_map(|a| a.child_by_field_name("left"))
        .filter(|l| l.kind() == "identifier" && is_name(m.src(*l), &["ЭтотОбъект", "ThisObject"]))
        .map(|l| r.node(m, l, "Свойство ЭтотОбъект доступно только для чтения"))
        .collect()
}
