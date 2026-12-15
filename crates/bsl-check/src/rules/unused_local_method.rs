//! UnusedLocalMethod: a non-export method nobody in the module calls.
//! Like BSL LS without the syntax helper: common modules and OneScript classes only (forms and object
//! modules have platform event handlers that look unused).
use super::Rule;
use crate::module::is_name;
use crate::{Diagnostic, Module};
use std::collections::HashSet;

pub static RULE: Rule = Rule { key: "UnusedLocalMethod", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
const PREFIXES: &[&str] = &["подключаемый_", "attachable_"];
const EXTENSION: &[&str] = &["Вместо", "Перед", "После", "ИзменениеИКонтроль", "Around", "Before", "After", "ChangeAndValidate"];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    // Every name used as a call, and every string (callbacks: `ОписаниеОповещения("Имя", ...)`,
    // `ПодключитьОбработчикОжидания("Имя", ...)`).
    let mut used: HashSet<String> = HashSet::new();
    m.walk(|n| match n.kind() {
        "method_call" => {
            if let Some(name) = n.child_by_field_name("name") {
                used.insert(m.src(name).to_lowercase());
            }
        }
        "string_content" => {
            used.insert(m.src(n).trim().to_lowercase());
        }
        _ => {}
    });
    let mut out = Vec::new();
    for method in m.methods() {
        let name = m.src(method.name());
        let lower = name.to_lowercase();
        if method.is_export() || PREFIXES.iter().any(|p| lower.starts_with(p)) || used.contains(&lower) {
            continue;
        }
        let ext = method.annotations().iter().any(|a| {
            let t = m.src(*a).trim_start_matches('&');
            is_name(t.split(['(', ' ', '\t']).next().unwrap_or("").trim(), EXTENSION)
        });
        if !ext {
            out.push(r.node(m, method.name(), format!("Метод \"{name}\" не вызывается в теле модуля")));
        }
    }
    out
}
