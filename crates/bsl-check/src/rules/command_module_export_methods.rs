//! CommandModuleExportMethods: export methods in a command module.
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "CommandModuleExportMethods", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.methods()
        .into_iter()
        .filter(|f| f.is_export())
        .map(|f| r.node(m, f.name(), "Не следует размещать экспортные методы в модулях команд и общих команд"))
        .collect()
}
