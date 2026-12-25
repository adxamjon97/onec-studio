//! IfConditionComplexity: more than 3 operands joined by И/ИЛИ in the condition of Если/ИначеЕсли.
use super::Rule;
use crate::module::{is_name, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "IfConditionComplexity", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };
/// BSL LS parameter `maxIfConditionComplexity`, default 3.
fn max() -> usize {
    crate::settings::int("IfConditionComplexity", "maxIfConditionComplexity", 3)
}

pub fn bool_ops(m: &Module, n: tree_sitter::Node) -> usize {
    let mut c = 0;
    crate::module::leaves(n, &mut |l| {
        if l.kind() == "operator" && is_name(m.src(l), &["И", "ИЛИ", "AND", "OR"]) {
            c += 1
        }
    });
    c
}

/// Conditions of Если and ИначеЕсли.
pub fn conditions<'a>(m: &'a Module) -> Vec<tree_sitter::Node<'a>> {
    m.of_kind(&["if_statement", "elseif_clause"])
        .into_iter()
        .filter_map(|n| kids(n).into_iter().find(|k| k.kind() == "expression"))
        .collect()
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    conditions(m)
        .into_iter()
        .filter(|e| bool_ops(m, *e) + 1 > max())
        .map(|e| r.node(m, e, "Выделите условие оператора Если в отдельный метод или переменную"))
        .collect()
}
