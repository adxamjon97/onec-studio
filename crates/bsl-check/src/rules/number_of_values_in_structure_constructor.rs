//! NumberOfValuesInStructureConstructor: `Новый Структура("А,Б,В,Г", 1, 2, 3, 4)` - more than 3 values.
use super::Rule;
use crate::module::{is_name, named};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "NumberOfValuesInStructureConstructor", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };
/// BSL LS parameter `maxValuesCount`, default 3.
fn max() -> usize {
    crate::settings::int("NumberOfValuesInStructureConstructor", "maxValuesCount", 3)
}

pub fn is_structure(s: &str) -> bool {
    is_name(s, &["Структура", "Structure", "ФиксированнаяСтруктура", "FixedStructure"])
}

/// Arguments of a call or a constructor (omitted ones count).
pub fn args(n: tree_sitter::Node) -> usize {
    let Some(a) = n.child_by_field_name("arguments") else { return 0 };
    let commas = crate::module::kids(a).iter().filter(|k| k.kind() == "," || k.kind() == "omitted_argument").count();
    if commas == 0 && named(a).is_empty() { 0 } else { commas + 1 }
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["new_expression"])
        .into_iter()
        .filter(|n| n.child_by_field_name("type").is_some_and(|t| is_structure(m.src(t))) && args(*n) > max() + 1)
        .map(|n| r.node(m, n, "Уменьшите количество значений свойств, передаваемых в конструктор структуры"))
        .collect()
}
