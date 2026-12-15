//! NonExportMethodsInApiRegion: a method without `Экспорт` inside `ПрограммныйИнтерфейс` /
//! `СлужебныйПрограммныйИнтерфейс`.
use super::empty_region::is_region;
use super::Rule;
use crate::module::{ancestors, is_name};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "NonExportMethodsInApiRegion", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
pub const API: &[&str] = &["ПрограммныйИнтерфейс", "СлужебныйПрограммныйИнтерфейс", "Public", "Internal"];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        if f.is_export() {
            continue;
        }
        // The outermost region around the method.
        let Some(root) = ancestors(f.0).filter(|a| is_region(*a)).last() else { continue };
        let Some(name) = root.child_by_field_name("name").map(|n| m.src(n)) else { continue };
        if is_name(name, API) {
            out.push(r.node(m, f.name(), format!("Переместите неэкспортный метод \"{}\" из области \"{name}\"", m.src(f.name()))));
        }
    }
    out
}
