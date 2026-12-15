//! NestedConstructorsInStructureDeclaration: `Новый Структура("А", Новый Массив(1))` - constructors with parameters
//! among the values of a structure.
use super::{number_of_values_in_structure_constructor::is_structure, Rule};
use crate::module::{kids, named};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "NestedConstructorsInStructureDeclaration", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["new_expression"]) {
        if !n.child_by_field_name("type").is_some_and(|t| is_structure(m.src(t))) {
            continue;
        }
        let Some(args) = n.child_by_field_name("arguments") else { continue };
        let ps = named(args);
        if ps.len() <= 1 {
            continue;
        }
        let nested = ps.iter().any(|p| {
            let inner = p.named_child(0);
            inner.is_some_and(|i| {
                matches!(i.kind(), "new_expression" | "new_expression_method")
                    && i.child_by_field_name("arguments").is_some_and(|a| !named(a).is_empty())
            })
        });
        let _ = kids;
        if nested {
            out.push(r.node(m, n, "Не используйте конструкторы с параметрами при объявлении структуры"));
        }
    }
    out
}
