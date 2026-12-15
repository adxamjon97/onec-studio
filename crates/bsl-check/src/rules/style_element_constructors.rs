//! StyleElementConstructors: `Новый Цвет/Шрифт/Рамка` instead of a style element.
use super::use_system_information::new_type;
use super::Rule;
use crate::module::is_name;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "StyleElementConstructors", kind: "ERROR", severity: "MINOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["new_expression", "new_expression_method"]) {
        if let Some(t) = new_type(m, n).filter(|t| is_name(t, &["Рамка", "Цвет", "Шрифт", "Color", "Border", "Font"])) {
            out.push(r.at(m, m.new_range(n), format!("Замените конструктор {t} на получение элемента стиля")));
        }
    }
    out
}
