//! TryNumber: `Попытка Число(...)` - an exception used to convert a value.
use super::{find_method::named_calls, Rule};
use crate::module::{ancestors, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "TryNumber", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

/// Is a node in the `Попытка` part (not `Исключение`) of a try statement?
pub fn in_try_part(n: tree_sitter::Node) -> bool {
    let mut child = n;
    for a in ancestors(n) {
        if a.kind() == "try_statement" {
            let except = kids(a).into_iter().find(|k| k.kind() == "EXCEPT_KEYWORD");
            if except.map_or(true, |e| child.start_byte() < e.start_byte()) {
                return true;
            }
        }
        child = a;
    }
    false
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    named_calls(m, &["Число", "Number"])
        .into_iter()
        .filter(|(n, g)| *g && in_try_part(*n))
        .map(|(n, _)| r.node(m, n.parent().unwrap(), "Не следует использовать исключения для приведения значения к типу"))
        .collect()
}
