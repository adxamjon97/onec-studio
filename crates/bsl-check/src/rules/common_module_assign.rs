//! CommonModuleAssign: a variable created by assignment that has the name of a common module
//! (it hides the module: calls through the name stop working).
use super::Rule;
use crate::module::implicit_definitions;
use crate::{config, Diagnostic, Module};

pub static RULE: Rule = Rule { key: "CommonModuleAssign", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let modules = config::objects(&m.path, "CommonModule");
    if modules.is_empty() {
        return vec![];
    }
    implicit_definitions(m)
        .into_iter()
        .filter(|n| modules.contains(&m.src(*n).to_lowercase()))
        .map(|n| r.node(m, n, format!("Переименуйте переменную, т.к {} - это имя общего модуля", m.src(n))))
        .collect()
}
