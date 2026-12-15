//! DeletingCollectionItem: `Для Каждого Э Из К Цикл К.Удалить(...)`.
use super::Rule;
use crate::module::{is_name, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "DeletingCollectionItem", kind: "ERROR", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.of_kind(&["for_each_statement"]) {
        let ks = kids(f);
        let Some(i) = ks.iter().position(|k| k.kind() == "IN_KEYWORD") else { continue };
        let Some(coll) = ks.get(i + 1).filter(|k| k.kind() == "expression") else { continue };
        let coll_text = m.compact(*coll);
        let mut stack: Vec<_> = ks[i + 2..].to_vec();
        while let Some(n) = stack.pop() {
            stack.extend(kids(n));
            if n.kind() != "call_statement" {
                continue;
            }
            let text = m.compact(n);
            let Some(ce) = n.named_child(0).filter(|c| c.kind() == "call_expression") else { continue };
            let Some(call) = kids(ce).into_iter().last().filter(|c| c.kind() == "method_call") else { continue };
            let Some(name) = call.child_by_field_name("name") else { continue };
            if !is_name(m.src(name), &["Удалить", "Delete"]) {
                continue;
            }
            if text.starts_with(&format!("{coll_text}.{}(", m.src(name).to_lowercase())) {
                out.push(r.node(m, n, format!("Не следует удалять элементы коллекции \"{}\" при ее обходе оператором \"Для каждого ... Из ... Цикл\"", m.src(*coll))));
            }
        }
    }
    out.sort_by_key(|d| d.range);
    out
}
