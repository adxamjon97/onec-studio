//! WrongUseOfRollbackTransactionMethod: `ОтменитьТранзакцию()` outside `Исключение` or not first there.
use super::find_method::{calls, named_calls};
use super::Rule;
use crate::module::{ancestors, kids};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "WrongUseOfRollbackTransactionMethod", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

/// The `Исключение` part a node is in: (try statement, the except keyword).
pub fn except_part(n: Node) -> Option<(Node, Node)> {
    let mut child = n;
    for a in ancestors(n) {
        if a.kind() == "try_statement" {
            if let Some(e) = kids(a).into_iter().find(|k| k.kind() == "EXCEPT_KEYWORD") {
                if child.start_byte() > e.start_byte() {
                    return Some((a, e));
                }
            }
        }
        child = a;
    }
    None
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let all = calls(m);
    named_calls(m, &["ОтменитьТранзакцию", "RollbackTransaction"])
        .into_iter()
        .filter(|(n, g)| {
            *g && match except_part(*n) {
                None => true,
                Some((t, e)) => {
                    // The first global call of the except part must be this one (by name).
                    let first = all.iter().find(|(c, cg)| *cg && c.start_byte() > e.start_byte() && c.end_byte() <= t.end_byte());
                    first.map_or(true, |(c, _)| m.src(*c) != m.src(*n))
                }
            }
        })
        .map(|(n, _)| r.node(m, n, "Метод ОтменитьТранзакцию() должен быть в попытке и первым методом блока исключения"))
        .collect()
}
