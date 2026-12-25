//! CommonModuleVariables: `Перем` at the module level of a common module (the platform does not allow it).
use super::{module_type, ModuleType, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "CommonModuleVariables", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    if module_type(&m.path) != ModuleType::Common {
        return Vec::new();
    }
    m.of_kind(&["var_definition"])
        .into_iter()
        .filter(|d| m.method_of(*d).is_none())
        .map(|d| {
            // with the `;` after it, as BSL LS
            let rest = &m.text[d.end_byte()..];
            let gap = rest.len() - rest.trim_start_matches([' ', '\t']).len();
            let end = if rest[gap..].starts_with(';') { d.end_byte() + gap + 1 } else { d.end_byte() };
            r.at(m, (m.pos(d.start_position()), m.pos_of_byte(end)), "Объявление переменных модуля (\"Перем\") в общем модуле не поддерживается платформой.")
        })
        .collect()
}
