//! PublicMethodsDescription: an export method of `ПрограммныйИнтерфейс` without a description.
use super::empty_region::is_region;
use super::Rule;
use crate::module::{ancestors, is_name};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "PublicMethodsDescription", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        if !f.is_export() || !f.description(m).is_empty() {
            continue;
        }
        let Some(root) = ancestors(f.0).filter(|a| is_region(*a)).last() else { continue };
        if root.child_by_field_name("name").is_some_and(|n| is_name(m.src(n), &["ПрограммныйИнтерфейс", "Public"])) {
            out.push(r.node(m, f.name(), "Добавьте описание метода программного интерфейса"));
        }
    }
    out
}
